//! A check turned off, a row ignored and what a release left out come back the same from their records, and hostile ones
//! are read errors.

use ecad_file::records::Op as Rec;
use ecad_model::connectivity::supply::Supply;
use ecad_model::document::project::ChecksLeftOut;
use ecad_model::geometry::units::{Amps, Mm2, Volts};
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
    let left =
        ChecksLeftOut { ignored: 3, off: [CheckKind::OpenEnd].into_iter().collect(), potentials: ["L2".parse().unwrap()].into_iter().collect() };
    let v = serde_json::to_value(&left).unwrap();
    assert_eq!(v, json!({"ignored": 3, "off": ["open-end"], "potentials": ["L2"]}));
    assert_eq!(serde_json::from_value::<ChecksLeftOut>(v).unwrap(), left);
}

/// What a potential follows, whether it is checked and the voltage between two lines come back the same, and are left
/// out of the record while they say nothing.
#[test]
fn a_potentials_choices_come_back_and_are_left_out_while_unset() {
    let before = ecad_model::ProjectSettings::default();
    let mut after = before.clone();
    let split = Supply::Ac1 { line_to_neutral: Volts(120.0), line_to_line: Some(Volts(240.0)), frequency: None };
    let p = after.wiring.potentials.iter_mut().find(|p| p.name.as_str() == "L1").unwrap();
    (p.supply, p.follows_incoming, p.checked) = (Some(split), true, false);
    let p = after.wiring.potentials.iter_mut().find(|p| p.name.as_str() == "L2").unwrap();
    (p.supply, p.protected_at, p.minimum_size) = (Some(split), Some(Amps(32.0)), Some(Mm2(0.75)));
    let op = Op::SetProjectSettings { before, after };
    let v = serde_json::to_value(Rec::from(&op)).unwrap();
    assert_eq!(decodes(&v), Some(op));
    let text = v.to_string();
    for (word, times) in [("follows_incoming", 1), ("checked", 1), ("line_to_line", 2), ("protected_at", 1), ("minimum_size", 1)] {
        assert_eq!(text.matches(word).count(), times, "{word}: {text}");
    }
}
