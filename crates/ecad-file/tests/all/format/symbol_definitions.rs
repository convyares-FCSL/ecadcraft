//! A definition's text slots, defaults and `derived_from` are left out of the record when empty, so
//! existing content hashes hold, and round-trip
//! when set; the op `SetDeviceDefinition` round-trips; a project symbol's content hash is
//! checked on read like any embedded definition's.

use crate::common::*;
use ecad_model::*;

fn symbol() -> Definition {
    let mut d = coil(3.0);
    d.texts = vec![
        TextSlot {
            text: ecad_model::SlotText::Tag,
            at: Pt::new(-6.0, 0.0),
            h: TextHAlign::Right,
            v: TextVAlign::Middle,
            rotation: ecad_model::geometry::units::Radians(0.0),
        },
        TextSlot {
            text: ecad_model::SlotText::Rating,
            at: Pt::new(6.0, -2.5),
            h: TextHAlign::Left,
            v: TextVAlign::Top,
            rotation: ecad_model::geometry::units::Radians(-0.0),
        },
    ];
    d.defaults = ecad_model::SymbolDefaults {
        key: Some(ecad_model::naming::text::Text::new("float1").unwrap()),
        prefix: Some(ecad_model::naming::text::Text::new("B").unwrap()),
        description: Some(ecad_model::naming::text::Text::new("Float switch").unwrap()),
        join: Some(ecad_model::Join::Device),
        has_polarity: true,
        ..Default::default()
    };
    d.derived_from = from_library(coil(3.0), DefinitionId(0x77), 7).origin;
    let seat = Seat::new(DeviceEdge::Left, 2, 3).unwrap();
    *d.panel = PanelSide {
        size: Some(ecad_model::objects::panel::DeviceSize::new(28.0, 35.0, Some(12.0))),
        mounting: Some(ecad_model::objects::panel::Mounting::Door),
        shape: Some(ecad_model::DeviceShape::Custom { blocks: ecad_model::ShapeBlock::read("28x35 at 0,0 depth 9").into_iter().collect() }),
        rail_at: Some(ecad_model::geometry::units::Mm(20.0)),
        cut_out: ecad_model::objects::panel::CutOutShape::read("22.5"),
        behind: Some(ecad_model::geometry::units::Mm(48.0)),
        seats: d.connection_points.iter().take(1).map(|p| (p.key.clone(), seat)).collect(),
    };
    d
}

#[test]
fn empty_new_fields_are_left_out_and_old_hashes_hold() {
    let bare = coil(3.0);
    let line = serde_json::to_string(&ecad_file::records::Definition::from(&bare)).unwrap();
    for word in ["texts", "defaults", "derived_from", "panel", "drawn_for"] {
        assert!(!line.contains(word), "{word} in {line}");
    }
    // The known hashes (`canonical_contracts`) pin the old record and hash; here: a slot, a
    // default or a source each change the hash.
    let h = ecad_file::definition_hash(&bare).unwrap();
    let full = symbol();
    for d in [
        Definition { texts: full.texts.clone(), ..bare.clone() },
        Definition { defaults: full.defaults.clone(), ..bare.clone() },
        Definition { derived_from: full.derived_from.clone(), ..bare.clone() },
        Definition { panel: full.panel.clone(), ..bare.clone() },
        Definition { drawn_for: DrawnFor::Panel, ..bare.clone() },
    ] {
        assert_ne!(ecad_file::definition_hash(&d).unwrap(), h);
    }
    // The origin is outside the hash; `derived_from` is inside it.
    let mut other = full.clone();
    other.origin = from_library(full.clone(), DefinitionId(0x99), 3).origin;
    assert_eq!(ecad_file::definition_hash(&other).unwrap(), ecad_file::definition_hash(&full).unwrap());
}

#[test]
fn a_project_symbol_and_set_component_definition_round_trip() {
    let mut f = fixture();
    let sym = from_library(symbol(), DefinitionId(0x48), 1);
    let id = DefinitionId(0x480);
    // A component with no placed symbol (a placed one must show its component's definition, I9).
    let c = DeviceId(0x4801);
    f.commit(
        "Symbol",
        vec![
            Op::EmbedDefinition { id, definition: sym.clone() },
            Op::CreateDevice { id: c, device: Device { definition: Some(f.d1), ..Default::default() } },
        ],
    );
    let op = Op::SetDeviceDefinition { id: c, before: Some(f.d1), after: Some(id) };
    let v = ecad_file::record::op_value(&op).unwrap();
    assert_eq!(v["op"], "SetDeviceDefinition");
    assert_eq!(v["v"], 1);
    assert!(v.get("before").is_some() && v.get("after").is_some(), "{v}");
    f.commit("Symbol changed", vec![op.clone()]);
    let none = Op::SetDeviceDefinition { id: c, before: Some(id), after: None };
    f.commit("No symbol", vec![none.clone()]);
    f.commit("Back", vec![none.inverse()]);

    let opened = reopened(&mut f.ledger);
    assert!(opened.report.damage.is_none());
    assert_eq!(opened.ledger.full_log().unwrap(), f.ledger.full_log().unwrap());
    assert_eq!(opened.ledger.document(), f.ledger.document());
    let read = &opened.ledger.document().definitions()[&id];
    assert_eq!(read, &sym);
    // A slot turned by -0.0 is one turned by 0.0: same record, same hash (it was written once
    // and failed the content-hash check on read).
    let mut zero = symbol();
    zero.texts[1].rotation = ecad_model::geometry::units::Radians(0.0);
    assert_eq!(ecad_file::definition_hash(&zero).unwrap(), ecad_file::definition_hash(&symbol()).unwrap());
    assert_eq!(opened.ledger.document().devices()[&c].definition, Some(id));
}

#[test]
fn an_edited_project_symbol_is_refused_on_read() {
    let sym = from_library(symbol(), DefinitionId(0x48), 1);
    let tx = Transaction {
        id: TxId(1),
        seq: 1,
        author: Author::User,
        label: "Symbol".parse().unwrap(),
        kind: TxKind::Edit,
        time_ms: None,
        ops: vec![Op::EmbedDefinition { id: DefinitionId(0x480), definition: sym }],
    };
    let mut v = ecad_file::record::tx_value(&tx).unwrap();
    assert!(ecad_file::record::decode_tx(&v).is_ok());
    // A hand edit of a default inside the record: the recorded hash no longer matches.
    v["ops"][0]["definition"]["defaults"]["description"] = "Float switcH".into();
    let e = ecad_file::record::decode_tx(&v).unwrap_err();
    assert!(format!("{e:?}").contains("content hash"), "{e:?}");
}

/// A symbol's family is one of the known words: it round-trips as its word, and a record naming
/// another is a read error (not a symbol of no family).
#[test]
fn a_symbols_family_is_a_known_word_on_read() {
    let mut d = symbol();
    d.defaults.family = Some(ecad_model::SymbolFamily::Other);
    let sym = from_library(d, DefinitionId(0x48), 1);
    let tx = Transaction {
        id: TxId(1),
        seq: 1,
        author: Author::User,
        label: "Symbol".parse().unwrap(),
        kind: TxKind::Edit,
        time_ms: None,
        ops: vec![Op::EmbedDefinition { id: DefinitionId(0x480), definition: sym }],
    };
    let mut v = ecad_file::record::tx_value(&tx).unwrap();
    assert_eq!(v["ops"][0]["definition"]["defaults"]["family"], "other");
    assert_eq!(ecad_file::record::decode_tx(&v).unwrap(), tx.into());
    v["ops"][0]["definition"]["defaults"]["family"] = "gadgets".into();
    let e = ecad_file::record::decode_tx(&v).unwrap_err();
    assert!(format!("{e:?}").contains("gadgets"), "{e:?}");
}

/// Whether a point is earth comes back as it was said, and is left out of the file where the symbol does not say.
#[test]
fn a_points_earth_is_stored_only_where_its_symbol_says_it() {
    for said in [None, Some(true), Some(false)] {
        let mut d = smart();
        d.smart = None;
        d.connection_points.iter_mut().for_each(|p| p.earth = said);
        let text = serde_json::to_string(&ecad_file::records::Definition::from(&d)).unwrap();
        assert_eq!(text.contains("\"earth\""), said.is_some(), "{text}");
        let back: ecad_file::records::Definition = serde_json::from_str(&text).unwrap();
        assert_eq!(Definition::from(back), d);
    }
}

/// A symbol that draws itself: a fuse that repeats, and two ready contacts.
fn smart() -> Definition {
    use ecad_model::objects::behaviour::{Behaviour, Function, FunctionWay, WayMoves};
    use ecad_model::objects::devices::PoleKind;
    use ecad_model::objects::smart::{Contacts, Once, Repeat, Role, Smart, WorkedBy, contact_key};
    let line = |x: f64| ecad_model::Graphic::from(Primitive::Line { a: Pt::new(x, 5.0), b: Pt::new(x, -5.0) });
    let point = ecad_model::ConnectionPointDef {
        key: "1".parse().unwrap(),
        label: None,
        at: Pt::new(0.0, -5.0),
        accepts: Default::default(),
        polarity: None,
        role: None,
        earth: None,
    };
    let way = |i: usize, pole: PoleKind| FunctionWay {
        pole,
        points: vec![contact_key(i, false), contact_key(i, true)],
        power: false,
        moves: WayMoves::WithDevice,
        closed_in: Vec::new(),
    };
    let ways = vec![way(0, PoleKind::No), way(1, PoleKind::Nc)];
    let made_of = Smart {
        graphics: vec![Once { piece: line(0.0), more: Some(Role::Repeats) }, Once { piece: line(-5.0), more: None }],
        points: vec![Once { piece: point, more: Some(Role::Repeats) }],
        repeat: Some(Repeat { count: 4, ..Repeat::default() }),
        contacts: Some(Contacts { at: Pt::new(60.0, 0.0), spacing: 10.0, worked_by: WorkedBy::Push }),
    };
    let mut d = Definition {
        behaviour: Box::new(Behaviour { main: Function { ways, ..Function::default() }, ..Behaviour::default() }),
        smart: Some(Box::new(made_of)),
        ..Definition::new("Smart".parse().unwrap())
    };
    d.draw_itself();
    d
}

/// Only what was drawn once is in the file, and the whole of it comes back.
#[test]
fn a_symbol_that_draws_itself_is_stored_as_it_was_drawn_once() {
    let d = smart();
    assert_eq!((d.connection_points.len(), d.graphics.len() > 10), (4 + 4, true), "it is drawn whole");
    let record = ecad_file::records::Definition::from(&d);
    assert_eq!((record.graphics.len(), record.connection_points.len()), (2, 1));
    let text = serde_json::to_string(&record).unwrap();
    assert!(!text.contains("\"1-2\""), "no key that a place gives: {text}");
    let back: ecad_file::records::Definition = serde_json::from_str(&text).unwrap();
    let back = Definition::from(back);
    assert_eq!(back, d);
    assert_eq!((&back.graphics, &back.connection_points), (&d.graphics, &d.connection_points), "the picture comes back the same");
}

/// The hash and the comparison are of what it was drawn of, never of what comes of it.
#[test]
fn what_comes_of_a_symbol_counts_for_nothing() {
    let d = smart();
    let mut undrawn = d.clone();
    (undrawn.graphics, undrawn.connection_points) = (Vec::new(), Vec::new());
    assert_eq!(undrawn, d);
    let hash = |d: &Definition| ecad_file::definition_hash(d).unwrap();
    assert_eq!(hash(&undrawn), hash(&d));
    let mut more = d.clone();
    if let Some(repeat) = more.smart.as_mut().and_then(|s| s.repeat.as_mut()) {
        repeat.count = 5;
    }
    assert!(more != d && hash(&more) != hash(&d), "it starts with one more, though it is not drawn again yet");
}

/// A plain symbol is written as it always was.
#[test]
fn a_plain_symbol_says_nothing_of_it() {
    let text = serde_json::to_string(&ecad_file::records::Definition::from(&symbol())).unwrap();
    assert!(!text.contains("smart") && !text.contains("\"more\""), "{text}");
}

#[test]
fn a_symbol_that_is_not_drawn_as_it_says_is_refused() {
    let mut f = fixture();
    let id = DefinitionId(0x481);
    let mut stale = smart();
    stale.graphics.pop();
    assert!(f.ledger.commit_at(Author::User, "Symbol", vec![Op::EmbedDefinition { id, definition: stale }], None).is_err());
    f.commit("Symbol", vec![Op::EmbedDefinition { id, definition: smart() }]);
}
