//! A text's turn on the page is 0 or 90 degrees: a location box label's turn round-trips, and any other number is
//! refused on read, naming it.

use ecad_model::*;

#[test]
fn a_text_turn_is_0_or_90_on_read() {
    let label = BoxLabel { anchor: Compass8::E, rotation: TextTurn::Quarter };
    let tx = Transaction {
        id: TxId(1),
        seq: 1,
        author: Author::User,
        label: "Box".parse().unwrap(),
        kind: TxKind::Edit,
        time_ms: None,
        ops: vec![Op::CreateAid { id: AidId(0x90), aid: Aid::Box(LocationBox { label: Some(label), ..LocationBox::default() }) }],
    };
    let mut v = ecad_file::record::tx_value(&tx, &[0; 32]).unwrap();
    let stored = &mut v["ops"][0]["aid"];
    let at = if stored["box"].is_object() { &mut stored["box"]["label"] } else { &mut stored["label"] };
    assert_eq!(at["rotation"], 90, "{at}");
    at["rotation"] = 45.into();
    let e = ecad_file::record::decode_tx(&v).unwrap_err();
    assert!(format!("{e:?}").contains("45"), "{e:?}");
    let v = ecad_file::record::tx_value(&tx, &[0; 32]).unwrap();
    assert_eq!(ecad_file::record::decode_tx(&v).unwrap(), tx.into());
}
