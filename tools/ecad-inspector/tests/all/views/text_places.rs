//! A symbol's text places (its representation's `texts`: an anchored tag turned a quarter, a hidden label at a point, a
//! hidden rating at an anchor) show in the Readable view of the transaction that links the symbol, and the Raw view's
//! stored bytes decode to the same.

use std::time::Duration;

use ecad_inspector::source::{FileSource, Source, VerifyState};
use ecad_model::{
    Author, Color, Compass8, Definition, DefinitionId, Device, DeviceId, Form, IdAllocator, Item, ItemId, ItemKind, Justify, LayerId, Op, Place,
    Placement, PointKey, Pt, Representation, RepresentationId, Style, Subject, SymbolInstance, TextPlace, TextPlaces, TextTurn,
};

use crate::common::*;

#[test]
fn a_symbols_text_places_are_shown_raw_and_readable() {
    let dir = TempDir::new("text-places");
    let mut l = history();
    let page = l.document().page_order()[0];
    let layer: LayerId = *l.document().layers().keys().next().unwrap();
    let mut ids = IdAllocator::seeded(0x7e7);
    let (d, c, item, r): (DefinitionId, DeviceId, ItemId, RepresentationId) = (ids.fresh(), ids.fresh(), ids.fresh(), ids.fresh());
    let definition = Definition { name: "coil".parse().unwrap(), ..Definition::new("d".parse().unwrap()) };
    let style = Style { layer, color: Color::ByLayer, linetype: "ByLayer".parse().unwrap(), lineweight: -1 };
    let instance = Item::new(page, style, ItemKind::Symbol(SymbolInstance { definition: d, placement: Placement::default() }));
    let texts = TextPlaces {
        tag: Some(TextPlace { place: Some(Place::Anchor(Compass8::Ne)), shown: true, rotation: TextTurn::Quarter }),
        labels: [(
            PointKey::def("A1"),
            TextPlace { place: Some(Place::At { at: Pt::new(3.0, -4.0), justify: Justify::RightTop }), shown: false, rotation: TextTurn::Upright },
        )]
        .into_iter()
        .collect(),
        rating: Some(TextPlace { place: Some(Place::Anchor(Compass8::W)), shown: false, rotation: TextTurn::Upright }),
        reference: Some(TextPlace { place: Some(Place::Anchor(Compass8::Se)), shown: true, rotation: TextTurn::Upright }),
    };
    let rep = Representation {
        subject: Subject::Device(c),
        page,
        form: Form::Symbol,
        role: ecad_model::Role::Part(ecad_model::PartRole::Head),
        items: vec![item],
        connection_points: Default::default(),
        texts,
        description: None,
        locked: false,
        draws: Default::default(),
    };
    l.commit(
        Author::User,
        "symbol",
        vec![
            Op::EmbedDefinition { id: d, definition },
            Op::CreateDevice { id: c, device: Device { definition: Some(d), ..Device::default() } },
            Op::AddItem { id: item, item: instance },
            Op::LinkRepresentation { id: r, rep },
        ],
    )
    .unwrap();
    let path = written(&dir, &l);

    let src = FileSource::from_path(&path);
    assert!(matches!(src.wait_verified(Duration::from_secs(60)), VerifyState::Done { .. }));
    let s = Some(&src as &dyn Source);
    let rows = ask(s, serde_json::json!({"op": "rows", "table": "transactions", "count": 1000}));
    let key = rows["ok"]["rows"].as_array().and_then(|r| r.last()).and_then(|r| r["key"].as_str()).map(str::to_string).expect("the last transaction");
    let readable = ask(s, serde_json::json!({"op": "row", "table": "transactions", "key": key, "form": "readable"}));
    let text = readable["ok"]["decoded"].to_string();
    assert!(text.contains(r#""texts":{"#), "the representation's texts in the readable record: {text}");
    assert!(text.contains(r#""tag":{"place":{"anchor":"ne"},"rotation":90}"#), "the anchored, turned tag: {text}");
    assert!(text.contains(r#""A1":{"place":{"at":{"#) && text.contains(r#""justify":"rt"}},"shown":false}"#), "the hidden label: {text}");
    assert!(text.contains(r#""rating":{"place":{"anchor":"w"},"shown":false}"#), "the hidden rating: {text}");
    assert!(text.contains(r#""reference":{"place":{"anchor":"se"}}"#), "the reference's place: {text}");
    let raw = ask(s, serde_json::json!({"op": "row", "table": "transactions", "key": key, "form": "raw"}));
    assert_eq!(raw["ok"]["truncated"], false);
    let hex = raw["ok"]["hex"].as_str().expect("the raw row");
    let bytes: Vec<u8> = (0..hex.len() / 2).filter_map(|i| u8::from_str_radix(hex.get(2 * i..2 * i + 2)?, 16).ok()).collect();
    let decoded = unpack_step(&path, &unhex(&key), &bytes).expect("the raw row decodes");
    assert!(decoded.to_string().contains(r#""rotation":90"#), "the turn in the raw row: {decoded}");
}
