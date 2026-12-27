//! A change of an object is recorded by the fields it changed: nothing that stayed is in the record, a list changes by
//! its entries, the change reads both ways, and one that does not fit what it applies to is refused.

use ecad_file::change::{Changes, FieldChange, field_text};
use ecad_model::*;
use proptest::prelude::*;
use serde_json::{Value, json};

use crate::common::*;
use crate::container::files::TempDir;

/// The changes from `a` to `b`, as the record holds them; they give `b` from `a` and `a` from `b`.
fn between(a: &Value, b: &Value) -> Value {
    let c = Changes::between(Some(a), Some(b)).unwrap();
    let v = serde_json::to_value(&c).unwrap();
    let c: Changes = serde_json::from_value(v.clone()).unwrap();
    assert_eq!(c.after(Some(a)).unwrap().as_ref(), Some(b), "{v}");
    assert_eq!(c.before(Some(b)).unwrap().as_ref(), Some(a), "{v}");
    v
}

#[test]
fn a_change_of_an_object_holds_only_what_differs() {
    let f = fixture();
    let (mut kinds, mut doc) = (std::collections::BTreeSet::new(), Document::default());
    for tx in f.ledger.log() {
        let v = ecad_file::record::tx_value(tx, &[0; 32]).unwrap();
        for op in v["ops"].as_array().unwrap() {
            let name = op["op"].as_str().unwrap();
            let Some(changes) = op.get("changes") else { continue };
            kinds.insert(name.to_string());
            let changes: Changes = serde_json::from_value(changes.clone()).unwrap();
            for c in &changes.0 {
                match c {
                    FieldChange::Value(c) => {
                        assert_ne!(c.from, c.to, "{name}: {}", field_text(&c.field));
                        let parts = |v: &Option<Value>| v.as_ref().is_some_and(Value::is_object);
                        assert!(!(parts(&c.from) && parts(&c.to)), "{name}: {} is changed whole", field_text(&c.field));
                    }
                    FieldChange::List(c) => {
                        assert!(c.runs.iter().all(|r| r.out != r.r#in), "{name}: {}", field_text(&c.field));
                    }
                }
            }
        }
        let read = ecad_file::record::decode_tx(&v).unwrap().apply(&mut doc).unwrap();
        assert_eq!(read, *tx);
    }
    assert_eq!(&doc, f.ledger.document());
    assert!(kinds.len() >= 16, "the fixture changes objects of many kinds: {kinds:?}");
}

/// One number of a cable with many cores: the record is the number, however many cores there are.
#[test]
fn an_edit_of_one_field_does_not_grow_with_the_object() {
    let size = |cores: usize| {
        let core = |i: usize| Core::unplaced(CoreLabel::new(&i.to_string()).ok());
        let before = Cable { cores: (1..=cores).map(core).collect(), ..Cable::default() };
        let mut after = before.clone();
        after.shield = Some(ecad_model::objects::styles::cable::Shield::Overall);
        if let Some(c) = after.cores.last_mut() {
            c.purpose = Purpose::Spare;
        }
        let ops: Vec<Op> = Op::modify_cable(CableId(1), &before, after).into_iter().collect();
        let tx = Transaction { id: TxId(1), seq: 1, author: Author::User, label: "x".parse().unwrap(), kind: TxKind::Edit, time_ms: None, ops };
        ecad_file::record::tx_value(&tx, &[0; 32]).unwrap().to_string().len()
    };
    let (few, many) = (size(2), size(400));
    assert!(many <= few + 4, "{few} bytes with 2 cores, {many} with 400");
}

#[test]
fn a_list_changes_by_its_entries() {
    let core = |id: &str, w: f64| json!({"id": id, "size": {"width": w}, "at": [w, 0.0]});
    let list = |v: Vec<Value>| json!({"cores": v});
    let abc = list(vec![core("a", 1.0), core("b", 2.0), core("c", 3.0)]);
    // One number of one entry.
    let v = between(&abc, &list(vec![core("a", 1.0), json!({"id": "b", "size": {"width": 9.0}, "at": [2.0, 0.0]}), core("c", 3.0)]));
    assert_eq!(v, json!([{"field": ["cores", 1, "size", "width"], "from": 2.0, "to": 9.0}]));
    // A point is one value.
    let v = between(&abc, &list(vec![core("a", 1.0), core("b", 2.0), json!({"id": "c", "size": {"width": 3.0}, "at": [3.0, 5.0]})]));
    assert_eq!(v, json!([{"field": ["cores", 2, "at"], "from": [3.0, 0.0], "to": [3.0, 5.0]}]));
    // One in front and one gone: the entry between them, changed too, keeps its place in the old list.
    let v = between(&abc, &list(vec![core("n", 7.0), core("a", 1.0), json!({"id": "c", "size": {"width": 4.0}, "at": [3.0, 0.0]})]));
    let runs = json!([{"index": 0, "in": [core("n", 7.0)]}, {"index": 1, "out": [core("b", 2.0)]}]);
    assert_eq!(v, json!([{"field": ["cores", 2, "size", "width"], "from": 3.0, "to": 4.0}, {"field": ["cores"], "runs": runs}]));
    // An entry put first is taken out and put in; the others stay.
    let v = between(&abc, &list(vec![core("c", 3.0), core("a", 1.0), core("b", 2.0)]));
    let runs = json!([{"index": 0, "in": [core("c", 3.0)]}, {"index": 2, "out": [core("c", 3.0)]}]);
    assert_eq!(v, json!([{"field": ["cores"], "runs": runs}]));
    // Entries of one value each, and a field that is `null` against one that is not there.
    let v = between(&json!({"w": ["1", "2", "3"], "n": null}), &json!({"w": ["1", "3"]}));
    assert_eq!(v, json!([{"field": ["n"], "from": null}, {"field": ["w"], "runs": [{"index": 1, "out": ["2"]}]}]));
}

#[test]
fn a_change_that_does_not_fit_is_refused() {
    let now = json!({"w": 1, "l": ["a", "b"], "p": {"x": 1}});
    let fits =
        |c: Value| serde_json::from_value::<Changes>(c).map_err(|e| e.to_string()).and_then(|c| c.after(Some(&now)).map_err(|e| e.to_string()));
    assert!(fits(json!([{"field": ["w"], "from": 1, "to": 2}])).is_ok());
    for bad in [
        json!([{"field": ["w"], "from": 3, "to": 2}]),
        json!([{"field": ["w"], "to": 2}]),
        json!([{"field": ["q"], "from": 1, "to": 2}]),
        json!([{"field": ["w", "x"], "from": 1, "to": 2}]),
        json!([{"field": ["l", 2], "from": "c", "to": "d"}]),
        json!([{"field": ["l", 0], "from": "a"}]),
        json!([{"field": [], "from": {"w": 1}}]),
        json!([{"field": ["p"], "runs": [{"index": 0, "in": [1]}]}]),
        json!([{"field": ["l"], "runs": [{"index": 3, "in": ["c"]}]}]),
        json!([{"field": ["l"], "runs": [{"index": 1, "out": ["a"]}]}]),
        json!([{"field": ["l"], "runs": [{"index": 1, "out": ["b", "c"]}]}]),
        json!([{"field": ["l"], "runs": [{"index": 1, "in": ["x"]}, {"index": 0, "in": ["y"]}]}]),
        json!([{"field": ["l"], "runs": [{"index": u64::MAX, "in": ["x"]}]}]),
        json!([{"field": ["w"], "from": 1, "to": 2, "was": 1}]),
    ] {
        assert!(fits(bad.clone()).is_err(), "{bad}");
    }
}

/// The steps before a file's snapshot are read back from the state after them: one step that changes an object more
/// than once, and makes and changes another, is undone and redone after opening.
#[test]
fn a_step_under_the_snapshot_is_undone_and_redone() {
    let dir = TempDir::new("changes-undo");
    let mut f = fixture();
    let (a, b): (CableId, CableId) = (f.ids.fresh(), f.ids.fresh());
    let core = |l: &str| Core::unplaced(CoreLabel::new(l).ok());
    let one = Cable { cores: vec![core("1"), core("2")], ..Cable::default() };
    f.ledger.commit(Author::User, "new", vec![Op::CreateCable { id: a, cable: one.clone() }]).unwrap();
    let start = f.ledger.document().clone();
    let two = Cable { cores: vec![core("1"), core("9"), core("2")], ..one.clone() };
    let three = Cable { cores: vec![core("9"), core("2")], ..two.clone() };
    let ops = vec![
        Op::ModifyCable { id: a, before: one.clone(), after: two.clone() },
        Op::CreateCable { id: b, cable: one.clone() },
        Op::ModifyCable { id: b, before: one, after: two.clone() },
        Op::ModifyCable { id: a, before: two, after: three },
    ];
    f.ledger.commit(Author::User, "several", ops).unwrap();
    let end = f.ledger.document().clone();
    let p = dir.path("a.ecad");
    let every = ecad_file::schema::SNAPSHOT_EVERY_RANGE.0;
    ecad_file::Project::create(ecad_file::Store::create(&p).unwrap(), PROJECT, &f.ledger, Some(1), WRITER, every).unwrap();
    let mut o = ecad_file::Project::open(ecad_file::Store::open(&p, true).unwrap(), SEED ^ 1, WRITER).unwrap();
    assert_eq!(o.ledger.base(), o.ledger.head(), "the step is under the snapshot");
    assert_eq!(o.ledger.document(), &end);
    o.ledger.undo(Author::User).unwrap();
    assert_eq!(o.ledger.document(), &start);
    o.ledger.redo(Author::User).unwrap();
    assert_eq!(o.ledger.document(), &end);
    assert!(o.ledger.replay_matches().unwrap());
}

fn any_value() -> impl Strategy<Value = Value> {
    let leaf = prop_oneof![Just(Value::Null), any::<bool>().prop_map(Value::from), (0i64..6).prop_map(Value::from), "[a-c]".prop_map(Value::from)];
    leaf.prop_recursive(4, 48, 8, |inner| {
        prop_oneof![
            proptest::collection::vec(inner.clone(), 0..8).prop_map(Value::Array),
            proptest::collection::btree_map(prop_oneof![Just("id".to_string()), "[a-d]"], inner, 0..5)
                .prop_map(|m| Value::Object(m.into_iter().collect())),
        ]
    })
}

proptest! {
    /// From any value to any other, and back.
    #[test]
    fn any_change_reads_both_ways(a in any_value(), b in any_value()) {
        between(&a, &b);
    }

    /// From a list to one with entries moved, taken out and put in, and back.
    #[test]
    fn any_change_of_a_list_reads_both_ways(ids in proptest::collection::vec(0u8..12, 0..14), to in proptest::collection::vec((0u8..12, 0u8..3), 0..14)) {
        let entry = |id: u8, w: u8| json!({"id": format!("{id}"), "w": w});
        between(&json!(ids.iter().map(|i| entry(*i, 0)).collect::<Vec<_>>()), &json!(to.iter().map(|(i, w)| entry(*i, *w)).collect::<Vec<_>>()));
    }
}
