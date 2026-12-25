//! A field rule comes back the same from its record at either level, and a hostile one is a read error.

use ecad_model::objects::fields::{FieldId, FieldName, FieldRule, RuleLevel};
use ecad_model::*;

fn record(at: RuleLevel) -> (Op, serde_json::Value) {
    use ecad_file::records::Op as Rec;
    let rule = FieldRule { required: Some(true), name: Some(FieldName::new("Article No").unwrap()) };
    let op = Op::SetFieldRule { at, field: FieldId::PartOrderCode, before: None, after: Some(rule) };
    let v = serde_json::to_value(Rec::from(&op)).unwrap();
    (op, v)
}

fn decodes(v: &serde_json::Value) -> bool {
    use ecad_file::records::Op as Rec;
    serde_json::from_value::<Rec>(v.clone()).ok().and_then(|r| Op::try_from(r).ok()).is_some()
}

#[test]
fn a_field_rule_comes_back_from_its_record_at_either_level() {
    use ecad_file::records::Op as Rec;
    for at in [RuleLevel::Project, RuleLevel::Standard] {
        let (op, v) = record(at);
        assert_eq!(v["SetFieldRule"]["field"], "part.supplier_part_no", "{v}");
        let back: Op = Rec::try_into(serde_json::from_value::<Rec>(v).unwrap()).unwrap();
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
        mutate(&|r| r["after"]["name"] = "x".repeat(41).into()),
        mutate(&|r| r["after"]["name"] = "".into()),
        mutate(&|r| r["after"]["name"] = "tab\there".into()),
        mutate(&|r| r["after"]["extra"] = true.into()),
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
