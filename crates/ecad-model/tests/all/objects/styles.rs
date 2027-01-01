//! The standard,
//! style records and their ops through apply, inverse, undo and redo, replay, diff, merge, the
//! invariants and the style-choice index.

use std::collections::BTreeMap;

use ecad_model::document::diff::ops_between;
use ecad_model::merge::apply;
use ecad_model::merge::state::{Choice, Inputs, Plan, Scope};
use ecad_model::naming::tag::HighWater;
use ecad_model::objects::library::{Library, fixture};
use ecad_model::objects::styles::{StyleLayer, StyleRecord, StyleRef};
use ecad_model::{Author, Device, DeviceId, Document, Ledger, LibraryId, ObjectRef, Op};

/// The ID of the company's standard in these tests.
const HOUSE: LibraryId = LibraryId(0x50);

/// The ops that make the company's standard `name`, on two layers that say nothing.
fn house(name: &str) -> Vec<Op> {
    fixture(HOUSE, ecad_model::objects::styles::StyleName::new(name).unwrap())
}

/// The op that gives the company's standard of `doc` the name `to`.
fn renamed(doc: &Document, to: &str) -> Op {
    let before = doc.libraries()[&HOUSE].clone();
    let after = Library { name: ecad_model::objects::styles::StyleName::new(to).unwrap(), ..before.clone() };
    Op::SetLibrary { id: HOUSE, before: Some(Box::new(before)), after: Some(Box::new(after)) }
}

/// The ops that go back from the company's standard of `doc` to the one below it.
fn back(doc: &Document) -> Vec<Op> {
    let house = doc.libraries()[&HOUSE].clone();
    let below = house.stands_on;
    vec![Op::SetStandard { before: Some(HOUSE), after: below }, Op::SetLibrary { id: HOUSE, before: Some(Box::new(house)), after: None }]
}

/// The name of the company's standard.
fn company(doc: &Document) -> Option<&str> {
    doc.company_library().map(|(_, l)| l.name.as_str())
}

fn rec(name: &str, fields: &[(&str, &str)]) -> StyleRecord {
    // A text style's fields, as a file holds them (numbers as numbers).
    let body: serde_json::Map<String, serde_json::Value> =
        fields.iter().map(|(k, v)| (k.to_string(), v.parse::<f64>().map_or_else(|_| serde_json::json!(v), |x| serde_json::json!(x)))).collect();
    StyleRecord::new(name, ecad_model::objects::styles::StyleBody::Text(serde_json::from_value(serde_json::Value::Object(body)).unwrap()))
}

fn tag() -> StyleRef {
    StyleRef::Builtin("tag".into())
}

fn set_style(layer: StyleLayer, id: StyleRef, before: Option<StyleRecord>, after: Option<StyleRecord>) -> Op {
    Op::SetStyle { layer, catalogue: ecad_model::StyleCatalogue::Text, id, before, after }
}

/// Every new op applied and inverted gives back the document exactly.
#[test]
fn each_op_inverts_exactly() {
    let mut l = Ledger::new(50);
    let empty = l.document().clone();
    let mut ops = house("House");
    ops.extend([
        Op::SetProperty { object: ObjectRef::Standard, key: "tags.coil.prefix".into(), before: None, after: Some("K".into()) },
        set_style(StyleLayer::Standard, tag(), None, Some(rec("", &[("height", "3")]))),
        set_style(StyleLayer::Project, StyleRef::Own(7), None, Some(rec("Tag large", &[("height", "5")]))),
    ]);
    l.commit(Author::User, "make", ops).unwrap();
    let doc = l.document().clone();
    assert_eq!(company(&doc), Some("House"));
    assert_eq!(doc.company().and_then(|s| s.values.get("tags.coil.prefix")).map(String::as_str), Some("K"));
    assert!(doc.styles().get(&ecad_model::StyleCatalogue::Text).is_some_and(|m| m.contains_key(&StyleRef::Own(7))));
    l.undo(Author::User).unwrap();
    assert_eq!(*l.document(), empty, "undo restores the empty document");
    l.redo(Author::User).unwrap();
    assert_eq!(*l.document(), doc, "redo restores it");
    // Replay from the log gives the same document.
    let replayed = Ledger::replay(l.full_log().unwrap(), 50).unwrap();
    assert_eq!(*replayed.document(), doc);
    assert!(replayed.document().check().is_ok());
}

#[test]
fn a_standard_layer_write_needs_a_standard() {
    let mut l = Ledger::new(50);
    let e = l.commit(Author::User, "x", vec![set_style(StyleLayer::Standard, tag(), None, Some(rec("", &[("height", "3")])))]).unwrap_err();
    assert!(e.to_string().contains("no standard"), "{e}");
    let e = l
        .commit(Author::User, "x", vec![Op::SetProperty { object: ObjectRef::Standard, key: "a.b".into(), before: None, after: Some("1".into()) }])
        .unwrap_err();
    assert!(e.to_string().contains("Standard"), "{e}");
    assert_eq!(*l.document(), Document::default(), "nothing changed");
}

/// The standard goes whole, in one step, and undo brings it back with what it said. One that is still picked can't go.
#[test]
fn removing_a_standard_takes_all_it_says() {
    let mut l = Ledger::new(50);
    l.commit(Author::User, "make", house("House")).unwrap();
    l.commit(Author::User, "value", vec![Op::SetProperty { object: ObjectRef::Standard, key: "a.b".into(), before: None, after: Some("1".into()) }])
        .unwrap();
    let ops = back(l.document());
    assert!(l.commit(Author::User, "remove", ops[1..].to_vec()).is_err(), "it is the project's standard still");
    l.commit(Author::User, "back to IEC", ops).unwrap();
    assert!(l.document().company().is_none());
    l.undo(Author::User).unwrap();
    assert_eq!(l.document().company().map(|s| s.values.len()), Some(1));
}

#[test]
fn a_stale_before_is_refused() {
    let mut l = Ledger::new(50);
    l.commit(Author::User, "a", vec![set_style(StyleLayer::Project, tag(), None, Some(rec("", &[("height", "3")])))]).unwrap();
    let e = l.commit(Author::User, "b", vec![set_style(StyleLayer::Project, tag(), None, Some(rec("", &[("height", "4")])))]).unwrap_err();
    assert!(e.to_string().contains("differs"), "{e}");
}

/// The catalogue is typed, so an unknown catalogue word in a stored op is a read
/// error, not a record of an unknown catalogue.
#[test]
fn an_unknown_catalogue_word_is_a_read_error() {
    let op =
        Op::SetStyle { layer: StyleLayer::Project, catalogue: ecad_model::StyleCatalogue::Text, id: tag(), before: None, after: Some(rec("", &[])) };
    let text = serde_json::to_string(&op).unwrap();
    assert!(serde_json::from_str::<Op>(&text).is_ok(), "{text}");
    let bad = text.replace("\"text\"", "\"line\"");
    assert_ne!(bad, text);
    assert!(serde_json::from_str::<Op>(&bad).is_err(), "{bad}");
}

#[test]
fn style_choices_are_indexed_and_kept() {
    let mut l = Ledger::new(50);
    let c = DeviceId(9);
    l.commit(Author::User, "c", vec![Op::CreateDevice { id: c, device: Device::default() }]).unwrap();
    let own = StyleRef::Own(7).text();
    let set = |before: Option<&str>, after: Option<&str>| Op::SetProperty {
        object: ObjectRef::Device(c),
        key: "text.tag.style".into(),
        before: before.map(str::to_string),
        after: after.map(str::to_string),
    };
    l.commit(Author::User, "choose", vec![set(None, Some(&own))]).unwrap();
    assert_eq!(l.document().style_users("text.tag.style", &own).collect::<Vec<_>>(), vec![ObjectRef::Device(c)]);
    assert!(l.document().check_index().is_ok());
    l.commit(Author::User, "other", vec![set(Some(&own), Some("tag"))]).unwrap();
    assert_eq!(l.document().style_users("text.tag.style", &own).count(), 0);
    assert_eq!(l.document().style_users("text.tag.style", "tag").count(), 1);
    l.undo(Author::User).unwrap();
    assert_eq!(l.document().style_users("text.tag.style", &own).count(), 1);
    assert!(l.document().check_index().is_ok());
    // A deleted device takes its choice with it.
    let comp = l.document().devices().get(&c).cloned().unwrap();
    l.commit(Author::User, "delete", vec![Op::DeleteDevice { id: c, device: comp }]).unwrap();
    assert_eq!(l.document().style_choices().filter(|(style, _, _)| *style == own.as_str()).count(), 0);
    assert!(l.document().check_index().is_ok());
}

/// The diff from one state to another gives ops that reproduce it, in an order each holds
/// (a library before it is picked as the standard, and out after another is).
#[test]
fn the_diff_round_trips_the_standard_and_styles() {
    let mut a = Ledger::new(50);
    a.commit(Author::User, "p", vec![set_style(StyleLayer::Project, tag(), None, Some(rec("", &[("colour", "RD")])))]).unwrap();
    let from = a.document().clone();
    let mut b = a.clone();
    b.commit(
        Author::User,
        "std",
        [
            house("House"),
            vec![
                Op::SetProperty { object: ObjectRef::Standard, key: "a.b".into(), before: None, after: Some("1".into()) },
                set_style(StyleLayer::Standard, StyleRef::Own(3), None, Some(rec("Big", &[("height", "6")]))),
                set_style(StyleLayer::Project, tag(), Some(rec("", &[("colour", "RD")])), None),
            ],
        ]
        .concat(),
    )
    .unwrap();
    let to = b.document().clone();
    for (x, y) in [(&from, &to), (&to, &from)] {
        let ops = ops_between(x, y, &|_| true);
        let mut l = Ledger::new(51);
        let mut d = x.clone();
        for op in &ops {
            op.apply(&mut d).unwrap();
        }
        assert_eq!(d, *y);
        let _ = &mut l;
    }
}

pub(crate) fn run_merge(a: &Document, t: &Document, s: &Document, scope: &Scope, choices: &BTreeMap<String, Choice>) -> Plan {
    let high = HighWater::default();
    let inp = Inputs {
        ancestor: a,
        target: t,
        source: s,
        scope,
        target_name: "main",
        source_name: "branch",
        keep_project_key: &|_| true,
        high: &high,
        edit_rule: &|_, _, v| Ok(v.to_string()),
        join: &|_, _, _| Err("no".into()),
    };
    apply::plan(&inp, choices)
}

/// A style record is merged whole: both branches changing it differently is one conflict, worded
/// with the style's name; one side's change merges. The company's standard is one unit: changed on both sides it is one question, and the
/// answer is one side's whole.
#[test]
fn style_records_merge_as_units() {
    let mut base = Ledger::new(50);
    let big = StyleRef::Own(3);
    base.commit(
        Author::User,
        "base",
        [house("House"), vec![set_style(StyleLayer::Project, big.clone(), None, Some(rec("Tag large", &[("height", "5")])))]].concat(),
    )
    .unwrap();
    let a = base.document().clone();
    let (mut t, mut s) = (base.clone(), base.clone());
    let t_ops = vec![
        set_style(StyleLayer::Project, big.clone(), Some(rec("Tag large", &[("height", "5")])), Some(rec("Tag large", &[("height", "6")]))),
        Op::SetProperty { object: ObjectRef::Standard, key: "x.one".into(), before: None, after: Some("1".into()) },
    ];
    let s_ops = vec![
        set_style(StyleLayer::Project, big.clone(), Some(rec("Tag large", &[("height", "5")])), Some(rec("Tag large", &[("height", "7")]))),
        Op::SetProperty { object: ObjectRef::Standard, key: "x.two".into(), before: None, after: Some("2".into()) },
        set_style(StyleLayer::Project, tag(), None, Some(rec("", &[("colour", "BU")]))),
    ];
    t.commit(Author::User, "t", t_ops.clone()).unwrap();
    s.commit(Author::User, "s", s_ops.clone()).unwrap();
    let mut scope = Scope::default();
    scope.add_ops(&t_ops);
    scope.add_ops(&s_ops);
    let plan = run_merge(&a, t.document(), s.document(), &scope, &BTreeMap::new());
    let style_conflicts: Vec<_> = plan.conflicts.iter().filter(|c| c.id.contains("style.")).collect();
    assert_eq!(style_conflicts.len(), 1, "{:?}", plan.conflicts);
    assert!(style_conflicts[0].what.contains("Text style \"Tag large\""), "{}", style_conflicts[0].what);
    let id = style_conflicts[0].id.clone();
    // Answered: the source's record, the other changes merged.
    let library = format!("project/library.{}", HOUSE.hex());
    assert_eq!(plan.conflicts.iter().filter(|c| c.id == library).count(), 1, "{:?}", plan.conflicts);
    let choices = BTreeMap::from([(id, Choice::Source), (library, Choice::Source)]);
    let plan = run_merge(&a, t.document(), s.document(), &scope, &choices);
    assert!(plan.unanswered.is_empty() && plan.problem.is_none(), "{:?} {:?}", plan.unanswered, plan.problem);
    let mut m = t.clone();
    m.commit(Author::User, "merge", plan.ops).unwrap();
    let d = m.document();
    assert_eq!(
        d.styles().get(&ecad_model::StyleCatalogue::Text).and_then(|x| x.get(&big)).and_then(|r| r.body.entry("height")).as_deref(),
        Some("7")
    );
    assert_eq!(
        d.styles().get(&ecad_model::StyleCatalogue::Text).and_then(|x| x.get(&tag())).and_then(|r| r.body.entry("colour")).as_deref(),
        Some("BU")
    );
    let values = &d.company().unwrap().values;
    assert_eq!((values.get("x.one").map(String::as_str), values.get("x.two").map(String::as_str)), (None, Some("2")), "the source's standard whole");
    assert!(d.check().is_ok());
}

/// A question on a library names both, says what differs, and has nothing picked beforehand.
#[test]
fn a_library_changed_on_both_sides_is_one_question() {
    let mut base = Ledger::new(50);
    base.commit(Author::User, "base", house("House")).unwrap();
    let to = |version: &str, prefix: &str| {
        let before = base.document().libraries()[&HOUSE].clone();
        let mut after = Library { version: Some(version.parse().unwrap()), ..before.clone() };
        after.copy.as_mut().unwrap().values.insert("tags.coil.prefix".into(), prefix.into());
        vec![Op::SetLibrary { id: HOUSE, before: Some(Box::new(before)), after: Some(Box::new(after)) }]
    };
    let id = format!("project/library.{}", HOUSE.hex());
    let (plan, none) = merged(&base, to("2", "K"), to("3", "CR"), &BTreeMap::new());
    assert!(none.is_none());
    let [c] = plan.conflicts.as_slice() else { panic!("{:?}", plan.conflicts) };
    assert_eq!((c.id.as_str(), c.chosen.as_ref()), (id.as_str(), None));
    assert_eq!(c.what, "Standard \"House\" \u{b7} changed on both");
    assert_eq!([c.target.as_str(), c.source.as_str()], ["House 2: tags.coil.prefix K", "House 3: tags.coil.prefix CR"]);
    for (choice, prefix) in [(Choice::Target, "K"), (Choice::Source, "CR")] {
        let (_, d) = merged(&base, to("2", "K"), to("3", "CR"), &BTreeMap::from([(id.clone(), choice)]));
        assert_eq!(d.unwrap().company().unwrap().values["tags.coil.prefix"], prefix);
    }
    // The same on both, or changed on one: no question.
    let (plan, d) = merged(&base, to("2", "K"), to("2", "K"), &BTreeMap::new());
    assert!(plan.conflicts.is_empty() && d.is_some());
    let other = vec![Op::SetProperty { object: ObjectRef::Project, key: "a".into(), before: None, after: Some("1".into()) }];
    let (plan, d) = merged(&base, other, to("3", "CR"), &BTreeMap::new());
    assert!(plan.conflicts.is_empty());
    assert_eq!(d.unwrap().libraries()[&HOUSE].named(), "House 3");
}

/// Renamed differently on both sides is a question.
#[test]
fn a_standard_renamed_on_both_sides_is_one_question() {
    let mut base = Ledger::new(50);
    base.commit(Author::User, "base", house("House")).unwrap();
    let to = |name: &str| vec![renamed(base.document(), name)];
    let (plan, _) = merged(&base, to("House A"), to("House B"), &BTreeMap::new());
    assert!(plan.conflicts.iter().any(|c| c.target == "House A" && c.source == "House B"), "{:?}", plan.conflicts);
}

pub(crate) fn merged(base: &Ledger, t_ops: Vec<Op>, s_ops: Vec<Op>, choices: &BTreeMap<String, Choice>) -> (Plan, Option<Document>) {
    let a = base.document().clone();
    let (mut t, mut s) = (base.clone(), base.clone());
    t.commit(Author::User, "t", t_ops.clone()).unwrap();
    s.commit(Author::User, "s", s_ops.clone()).unwrap();
    let mut scope = Scope::default();
    scope.add_ops(&t_ops);
    scope.add_ops(&s_ops);
    let plan = run_merge(&a, t.document(), s.document(), &scope, choices);
    if !plan.unanswered.is_empty() || plan.problem.is_some() {
        return (plan, None);
    }
    let mut m = t.clone();
    if !plan.ops.is_empty() {
        m.commit(Author::User, "merge", plan.ops.clone()).unwrap();
    }
    let d = m.document().clone();
    assert!(d.check().is_ok());
    (plan, Some(d))
}

/// A standard removed on one side while the other side
/// changes a value or a standard-layer style is one conflict; either answer keeps the result whole
/// (the standard with the other side's changes, or no standard), never a silent loss.
#[test]
fn a_standard_removed_on_one_side_and_changed_on_the_other_is_one_conflict() {
    let mut base = Ledger::new(50);
    base.commit(Author::User, "base", house("House")).unwrap();
    let remove = || back(base.document());
    let id = format!("project/library.{}", HOUSE.hex());
    let value = || vec![Op::SetProperty { object: ObjectRef::Standard, key: "text.tag.style".into(), before: None, after: Some("x".into()) }];
    let style = || vec![set_style(StyleLayer::Standard, tag(), None, Some(rec("", &[("colour", "RD")])))];

    // The target removes, the source adds a value.
    let (plan, _) = merged(&base, remove(), value(), &BTreeMap::new());
    let c: Vec<_> = plan.conflicts.iter().filter(|c| c.id == id).collect();
    assert_eq!(c.len(), 1, "{:?}", plan.conflicts);
    assert_eq!(plan.conflicts.len(), 1, "one conflict, not one per key: {:?}", plan.conflicts);
    assert!(c[0].what.contains("Standard \"House\"") && c[0].what.contains("removed on main; changed on branch"), "{}", c[0].what);
    let keep = BTreeMap::from([(id.clone(), Choice::Source)]);
    let d = merged(&base, remove(), value(), &keep).1.unwrap();
    let st = d.company().expect("kept with the branch's change");
    assert_eq!((company(&d).unwrap(), st.values.get("text.tag.style").map(String::as_str)), ("House", Some("x")));
    let drop = BTreeMap::from([(id.clone(), Choice::Target)]);
    assert!(merged(&base, remove(), value(), &drop).1.unwrap().company().is_none());

    // The mirror: the target adds a standard-layer style, the source removes.
    let (plan, _) = merged(&base, style(), remove(), &BTreeMap::new());
    assert_eq!(plan.conflicts.iter().map(|c| c.id.as_str()).collect::<Vec<_>>(), vec![id.as_str()], "{:?}", plan.conflicts);
    let keep = BTreeMap::from([(id.clone(), Choice::Target)]);
    let d = merged(&base, style(), remove(), &keep).1.unwrap();
    let st = d.company().unwrap();
    assert!(st.styles.get(&ecad_model::StyleCatalogue::Text).is_some_and(|m| m.contains_key(&tag())), "{st:?}");
    let drop = BTreeMap::from([(id.clone(), Choice::Source)]);
    assert!(merged(&base, style(), remove(), &drop).1.unwrap().company().is_none());

    // Removed on one side, untouched on the other: it goes, no conflict.
    let (plan, d) = merged(
        &base,
        remove(),
        vec![Op::SetProperty { object: ObjectRef::Project, key: "a".into(), before: None, after: Some("1".into()) }],
        &BTreeMap::new(),
    );
    assert!(plan.conflicts.is_empty(), "{:?}", plan.conflicts);
    assert!(d.unwrap().company().is_none());
}
