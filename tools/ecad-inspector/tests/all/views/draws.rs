//! What one placed symbol draws of a symbol that draws itself, and where its device's contacts are closed, show in the Readable view as they are
//! stored; the finished picture is in no row, and the Raw view is the stored bytes.

use std::time::Duration;

use ecad_inspector::source::{FileSource, Source, VerifyState};
use ecad_model::geometry::point::PointKey;
use ecad_model::objects::behaviour::{Function, FunctionWay, Said, SaidFunction, WayMoves};
use ecad_model::objects::devices::PoleKind;
use ecad_model::objects::smart::{Contacts, Draws, Once, Repeat, Role as More, Smart, WorkedBy};
use ecad_model::{
    Author, Color, ConnectionPointDef, Definition, DefinitionId, Device, DeviceId, Form, IdAllocator, Item, ItemId, ItemKind, LayerId, Op, Placement,
    Primitive, Pt, Representation, RepresentationId, Style, Subject, SymbolInstance,
};

use crate::common::*;

#[test]
fn what_a_placed_symbol_draws_is_shown_raw_and_readable() {
    let dir = TempDir::new("draws");
    let mut l = history();
    let page = l.document().page_order()[0];
    let layer: LayerId = *l.document().layers().keys().next().unwrap();
    let mut ids = IdAllocator::seeded(0x95);
    let (d, c, item, r): (DefinitionId, DeviceId, ItemId, RepresentationId) = (ids.fresh(), ids.fresh(), ids.fresh(), ids.fresh());
    let way = |n: usize| FunctionWay {
        pole: PoleKind::No,
        points: [1, 2].map(|end| PointKey::def(&format!("c{n}-{end}"))).to_vec(),
        power: false,
        moves: WayMoves::default(),
        closed_in: vec![0],
    };
    let line = Primitive::Line { a: Pt::new(-20.0, 0.0), b: Pt::new(-20.0, 5.0) };
    let mut definition = Definition {
        smart: Some(Box::new(Smart {
            graphics: vec![Once { piece: line.into(), more: Some(More::Repeats) }],
            points: Vec::<Once<ConnectionPointDef>>::new(),
            repeat: Some(Repeat::default()),
            contacts: Some(Contacts { at: Pt::new(0.0, 0.0), spacing: 10.0, worked_by: WorkedBy::Turn }),
        })),
        ..Definition::new("d".parse().unwrap())
    };
    definition.behaviour.main = Function { ways: vec![way(1), way(2)], ..Function::default() };
    definition.draw_itself();
    let style = Style { layer, color: Color::ByLayer, linetype: "ByLayer".parse().unwrap(), lineweight: -1 };
    let instance = Item::new(page, style, ItemKind::Symbol(SymbolInstance { definition: d, placement: Placement::default() }));
    let said = Said { main: SaidFunction { closed_in: [(2, vec![0, 2])].into(), ..SaidFunction::default() }, ..Said::default() };
    let rep = Representation {
        subject: Subject::Device(c),
        page,
        form: Form::Symbol,
        role: ecad_model::Role::Part(ecad_model::PartRole::Head),
        items: vec![item],
        connection_points: Default::default(),
        texts: Default::default(),
        description: None,
        locked: false,
        draws: Draws { count: Some(5), contacts: Some([2].into()) },
    };
    let device = Device { definition: Some(d), behaviour: Some(Box::new(said)), ..Device::default() };
    let ops = vec![
        Op::EmbedDefinition { id: d, definition },
        Op::CreateDevice { id: c, device },
        Op::AddItem { id: item, item: instance },
        Op::LinkRepresentation { id: r, rep },
    ];
    l.commit(Author::User, "symbol", ops).unwrap();
    let path = written(&dir, &l);

    let src = FileSource::from_path(&path);
    assert!(matches!(src.wait_verified(Duration::from_secs(60)), VerifyState::Done { .. }));
    let s = Some(&src as &dyn Source);
    let rows = ask(s, serde_json::json!({"op": "rows", "table": "transactions", "count": 1000}));
    let key = rows["ok"]["rows"].as_array().and_then(|r| r.last()).and_then(|r| r["key"].as_str()).map(str::to_string).expect("the last transaction");
    let row = |form: &str| ask(s, serde_json::json!({"op": "row", "table": "transactions", "key": key, "form": form}));
    let readable = row("readable")["ok"]["decoded"].to_string();
    for said in [r#""draws":{"#, r#""count":5"#, r#""contacts":[2]"#, r#""closed_in":{"2":[0,2]}"#, r#""more":"repeats""#] {
        assert!(readable.contains(said), "{said}: {readable}");
    }
    assert!(
        !readable.contains(r#""c2-1","#) || !readable.contains(r#""label":"23""#),
        "a contact's printed number is worked out, never stored: {readable}"
    );
    let raw = row("raw");
    let hex = raw["ok"]["hex"].as_str().expect("the raw row");
    let bytes: Vec<u8> = (0..hex.len() / 2).filter_map(|i| u8::from_str_radix(hex.get(2 * i..2 * i + 2)?, 16).ok()).collect();
    let decoded = unpack_step(&path, &unhex(&key), &bytes).expect("the raw row decodes").to_string();
    assert!(decoded.contains(r#""draws":{"#) && decoded.contains(r#""count":5"#), "the raw row: {decoded}");
}
