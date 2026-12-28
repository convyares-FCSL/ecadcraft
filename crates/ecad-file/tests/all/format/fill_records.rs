//! An item's fill and its place from back to front come back the same from a record, an item without them has neither word
//! in its record, and a fill an item cannot have is a read error. The same for a trunking run or a cut-out of a panel layout page.

use crate::common::{op_record, read_op, style};
use ecad_model::*;

const PAGE: PageId = PageId(0x61);
const LAYER: LayerId = LayerId(0x62);

fn record(item: Item) -> (Op, serde_json::Value) {
    let op = Op::AddItem { id: ItemId(0x63), item };
    let v = op_record(&op);
    (op, v)
}

fn circle() -> Item {
    Item::new(PAGE, style(LAYER), ItemKind::Primitive(Primitive::Circle { center: Pt::new(5.0, 5.0), radius: 4.0 }))
}

/// Whether the record reads: it decodes, and the project it makes keeps the document's rules.
fn reads(v: &serde_json::Value) -> bool {
    let Some(op) = read_op(v, &Document::default()).ok() else { return false };
    let mut doc = Document::default();
    let setup = [
        Op::AddPage { id: PAGE, page: Page::titled("Fills").unwrap(), index: 0 },
        Op::AddLayer { id: LAYER, layer: Layer { name: "0".parse().unwrap() } },
    ];
    for s in setup {
        s.apply(&mut doc).expect("the page and layer");
    }
    op.apply(&mut doc).is_ok() && doc.check().is_ok()
}

#[test]
fn a_fill_and_an_order_come_back_from_a_record() {
    for pattern in [FillPattern::Solid, FillPattern::Lines { spacing: 2.5 }, FillPattern::Dots { spacing: 0.1 }] {
        let (op, v) = record(Item { fill: Some(ShapeFill { pattern, color: Color::Rgb(0xD9_D9D9) }), order: -2, ..circle() });
        assert!(reads(&v), "{v}");
        assert_eq!(read_op(&v, &Document::default()).unwrap(), op);
    }
    let (_, plain) = record(circle());
    assert!(reads(&plain) && plain["AddItem"]["item"].get("fill").is_none() && plain["AddItem"]["item"].get("order").is_none(), "{plain}");
}

#[test]
fn a_fill_an_item_cannot_have_is_a_read_error() {
    let fill = |spacing| Some(ShapeFill { pattern: FillPattern::Lines { spacing }, color: Color::ByLayer });
    assert!(!reads(&record(Item { fill: fill(0.0), ..circle() }).1), "lines on each other");
    let line = ItemKind::Primitive(Primitive::Line { a: Pt::new(0.0, 0.0), b: Pt::new(1.0, 0.0) });
    assert!(!reads(&record(Item { fill: fill(2.0), kind: line, ..circle() }).1), "a line has no inside");
}

#[test]
fn the_look_of_a_panel_item_comes_back_from_its_pages_record() {
    let own = ItemFill::Own(ShapeFill { pattern: FillPattern::Dots { spacing: 2.5 }, color: Color::Rgb(0xD9_D9D9) });
    let looks = [(PanelItemId(1), ItemLook { fill: own, order: -1 }), (PanelItemId(2), ItemLook { fill: ItemFill::None, order: 0 })];
    let page = Page { panel_looks: looks.into_iter().collect(), ..Page::titled("Panel").unwrap() };
    let op = Op::AddPage { id: PAGE, page, index: 0 };
    let v = op_record(&op);
    assert!(v.to_string().contains(r#"{"fill":"none"}"#), "an order of 0 is left out: {v}");
    assert_eq!(read_op(&v, &Document::default()).unwrap(), op);
    let plain = op_record(&Op::AddPage { id: PAGE, page: Page::titled("Panel").unwrap(), index: 0 });
    assert!(!plain.to_string().contains("panel_looks"), "{plain}");
}
