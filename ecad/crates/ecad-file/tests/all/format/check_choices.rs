//! A check turned off, a row ignored and what a release left out come back the same from their records, and hostile ones
//! are read errors.

use ecad_file::records::Op as Rec;
use ecad_model::document::project::ChecksLeftOut;
use ecad_model::objects::checks::{About, CheckKind, Finding, Ignore};
use ecad_model::objects::fields::RuleLevel;
use ecad_model::*;
use serde_json::{Value, json};

fn decodes(v: &Value) -> Option<Op> {
    serde_json::from_value::<Rec>(v.clone()).ok().and_then(|r| Op::try_from(r).ok())
}

fn ignore() -> Op {
    let finding = Finding::new(CheckKind::JoinsPotentials, [About::Device(DeviceId(7)), About::Potential(PotentialId(3))], ["2.5".into()]);
    Op::SetIgnore { finding, before: None, after: Some(Ignore { reason: Some("As built".parse().unwrap()) }) }
}

#[test]
fn a_switch_and_an_ignored_row_come_back_from_their_records() {
    for at in [RuleLevel::Project, RuleLevel::Standard] {
        let op = Op::SetCheckSwitch { at, check: CheckKind::OpenEnd, before: Some(true), after: Some(false) };
        assert_eq!(decodes(&serde_json::to_value(Rec::from(&op)).unwrap()), Some(op));
    }
    assert_eq!(decodes(&serde_json::to_value(Rec::from(&ignore())).unwrap()), Some(ignore()));
}

#[test]
fn a_hostile_switch_or_ignore_is_a_read_error() {
    let v = serde_json::to_value(Rec::from(&ignore())).unwrap();
    let change = |f: &dyn Fn(&mut Value)| {
        let mut x = v.clone();
        f(&mut x["SetIgnore"]);
        x
    };
    let hostile = [
        change(&|r| r["finding"]["check"] = "no-such-check".into()),
        change(&|r| r["finding"]["about"][0] = json!({"page_number": "3"})),
        change(&|r| r["finding"]["facts"][0] = "x".repeat(256).into()),
        change(&|r| r["finding"]["colour"] = "red".into()),
        change(&|r| r["after"]["reason"] = "x".repeat(256).into()),
        change(&|r| r["after"]["reason"] = "tab\there".into()),
        json!({"SetCheckSwitch": {"at": "page", "check": "open-end", "before": null, "after": false}}),
        json!({"SetCheckSwitch": {"at": "project", "check": "open-end", "before": null, "after": "off"}}),
    ];
    for h in hostile {
        assert!(decodes(&h).is_none(), "{h}");
    }
}

#[test]
fn what_a_release_left_out_is_on_its_revision() {
    let left = ChecksLeftOut { ignored: 3, off: [CheckKind::OpenEnd].into_iter().collect() };
    let v = serde_json::to_value(&left).unwrap();
    assert_eq!(v, json!({"ignored": 3, "off": ["open-end"]}));
    assert_eq!(serde_json::from_value::<ChecksLeftOut>(v).unwrap(), left);
}
