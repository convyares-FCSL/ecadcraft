//! A field rule comes back the same from its record at either level, and a hostile one is a read error.

use crate::common::{op_record, read_op};
use ecad_model::objects::fields::{FieldId, FieldName, FieldRule, Object, RuleLevel};
use ecad_model::*;

fn record(at: RuleLevel) -> (Op, serde_json::Value) {
    let rule = FieldRule { required: Some(true), name: Some(FieldName::new("Article No").unwrap()), ..FieldRule::default() };
    let op = Op::SetFieldRule { at, field: FieldId::PartOrderCode, before: None, after: Some(rule) };
    let v = op_record(&op);
    (op, v)
}

fn decodes(v: &serde_json::Value) -> bool {
    read_op(v, &Document::default()).ok().is_some()
}

#[test]
fn a_field_rule_comes_back_from_its_record_at_either_level() {
    for at in [RuleLevel::Project, RuleLevel::Standard] {
        let (op, v) = record(at);
        assert_eq!(v["SetFieldRule"]["field"], "part.supplier_part_no", "{v}");
        let back = read_op(&v, &Document::default()).unwrap();
        assert_eq!(back, op);
    }
}

#[test]
fn a_hostile_field_rule_record_is_a_read_error() {
    let (_, v) = record(RuleLevel::Project);
    assert!(decodes(&v), "{v}");
    let mutate = |f: &dyn Fn(&mut serde_json::Value)| {
        let mut x = v.clone();
        f(&mut x["SetFieldRule"]);
        x
    };
    let hostile = [
        mutate(&|r| r["field"] = "part.colour".into()),
        mutate(&|r| r["changes"][0]["to"]["name"] = "x".repeat(41).into()),
        mutate(&|r| r["changes"][0]["to"]["name"] = "".into()),
        mutate(&|r| r["changes"][0]["to"]["name"] = "tab\there".into()),
        mutate(&|r| r["changes"][0]["to"]["extra"] = true.into()),
        mutate(&|r| r["at"] = "page".into()),
    ];
    for h in hostile {
        assert!(!decodes(&h), "{h}");
    }
}

/// A rule at the Standard level needs a standard, and an empty rule is never stored.
#[test]
fn a_field_rule_needs_its_level_and_a_rule() {
    let (op, _) = record(RuleLevel::Standard);
    assert!(op.apply(&mut Document::default()).is_err(), "no standard");
    let empty = Op::SetFieldRule { at: RuleLevel::Project, field: FieldId::PartOrderCode, before: None, after: Some(FieldRule::default()) };
    assert!(empty.apply(&mut Document::default()).is_err());
}

/// A user field's kind and printing come back at either level; a rule that no such field can have is not taken from a file.
#[test]
fn a_user_field_s_kind_and_printing_come_back_and_a_hostile_one_is_not_taken() {
    let taken = |v: &serde_json::Value| read_op(v, &Document::default()).is_ok_and(|op| op.apply(&mut Document::default()).is_ok());
    let list = UserFieldKind::List(vec!["Shop".parse().unwrap(), "Site".parse().unwrap()]);
    for (at, kind) in [(RuleLevel::Project, UserFieldKind::Number), (RuleLevel::Standard, list), (RuleLevel::Project, UserFieldKind::Text)] {
        let rule = FieldRule { kind: Some(kind), prints: Some(true), ..FieldRule::default() };
        let op = Op::SetFieldRule { at, field: FieldId::User(Object::Connector, ecad_model::UserFieldNo::Two), before: None, after: Some(rule) };
        assert_eq!(read_op(&op_record(&op), &Document::default()).unwrap(), op);
    }
    let number = FieldRule { kind: Some(UserFieldKind::Number), ..FieldRule::default() };
    let good = op_record(&Op::SetFieldRule {
        at: RuleLevel::Project,
        field: FieldId::User(Object::Wire, ecad_model::UserFieldNo::One),
        before: None,
        after: Some(number),
    });
    assert!(taken(&good));
    for (key, bad) in [
        ("kind", serde_json::json!("date")),
        ("kind", serde_json::json!({"list": []})),
        ("kind", serde_json::json!({"list": ["Shop", "Shop"]})),
        ("required", serde_json::json!(true)),
    ] {
        let mut v = good.clone();
        v["SetFieldRule"]["changes"][0]["to"][key] = bad.clone();
        assert!(!taken(&v), "{key} {bad}");
    }
    // A device's is a default of its own, a page's its title block's; and no other field than a person's own has either.
    let printing = |field: &str| {
        let mut v = good.clone();
        v["SetFieldRule"]["field"] = field.into();
        v["SetFieldRule"]["changes"][0]["to"] = serde_json::json!({"prints": true});
        taken(&v)
    };
    assert_eq!(["wire.user_1", "location.user_1", "device.user_1", "page.user_1", "wire.number"].map(printing), [true, true, false, false, false]);
}
