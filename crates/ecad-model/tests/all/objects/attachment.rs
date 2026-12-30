//! Tests kept in a project: what a commit refuses, the stored form, and two branches that both have one.

use std::collections::BTreeMap;

use ecad_model::merge::state::Choice;
use ecad_model::objects::attachment::{AssetHash, AttachmentKind};
use ecad_model::{Attachment, AttachmentId, Author, Document, Ledger, Op};

use super::styles::merged;

const PUMP: AttachmentId = AttachmentId(0x10);
const OTHER: AttachmentId = AttachmentId(0x20);

fn of(kind: AttachmentKind, name: &str, content: u8) -> Box<Attachment> {
    Box::new(Attachment { name: name.parse().unwrap(), kind, hash: AssetHash([content; 32]), bytes: 100 })
}

fn test(name: &str, content: u8) -> Box<Attachment> {
    of(AttachmentKind::Test, name, content)
}

fn create(id: AttachmentId, attachment: Box<Attachment>) -> Vec<Op> {
    vec![Op::CreateAttachment { id, attachment }]
}

fn change(content: u8) -> Vec<Op> {
    vec![Op::ModifyAttachment { id: PUMP, before: test("Pump", 1), after: test("Pump", content) }]
}

/// The names of `d` with the content of each.
fn names(d: &Document) -> Vec<(String, u8)> {
    let mut out: Vec<_> = d.attachments().values().map(|x| (x.name.to_string(), x.hash.0[0])).collect();
    out.sort();
    out
}

fn row(name: &str, content: u8) -> (String, u8) {
    (name.to_string(), content)
}

#[test]
fn a_name_is_there_once_and_so_is_the_shared_setup() {
    let mut l = Ledger::new(70);
    l.commit(Author::User, "test", create(PUMP, test("Pump", 1))).unwrap();
    assert!(l.commit(Author::User, "again", create(OTHER, test("PUMP", 2))).is_err(), "in any case of letters");
    let setup = |content| of(AttachmentKind::SimulationSetup, "Setup", content);
    l.commit(Author::User, "setup", create(OTHER, setup(3))).unwrap();
    assert!(l.commit(Author::User, "again", create(AttachmentId(0x30), of(AttachmentKind::SimulationSetup, "Another", 4))).is_err());
    assert!(serde_json::from_str::<Attachment>(r#"{"name":"Pump","kind":"test","hash":"00","bytes":1}"#).is_err());
    let mut more = serde_json::to_value(test("Pump", 1)).unwrap();
    assert_eq!(serde_json::from_value::<Attachment>(more.clone()).unwrap(), *test("Pump", 1));
    more["ran"] = serde_json::json!(true);
    assert!(serde_json::from_value::<Attachment>(more).is_err(), "what it does not know is refused");
}

/// Merges the two and answers its one question with each of `answers`.
fn answered(base: &Ledger, t: &[Op], s: &[Op], answers: &[(Choice, Vec<(String, u8)>)]) {
    let (plan, _) = merged(base, t.to_vec(), s.to_vec(), &BTreeMap::new());
    assert_eq!(plan.unanswered.len(), 1, "{:?}", plan.conflicts);
    let id = plan.conflicts[0].id.clone();
    for (choice, want) in answers {
        let (plan, d) = merged(base, t.to_vec(), s.to_vec(), &BTreeMap::from([(id.clone(), choice.clone())]));
        let d = d.unwrap_or_else(|| panic!("{choice:?}: {:?} {:?}", plan.unanswered, plan.problem));
        assert_eq!(names(&d), *want, "{choice:?}");
    }
}

#[test]
fn a_test_that_both_branches_have_otherwise_is_one_of_them_or_both() {
    let mut base = Ledger::new(71);
    base.commit(Author::User, "test", create(PUMP, test("Pump", 1))).unwrap();
    // One side alone: no question.
    let (_, d) = merged(&base, create(OTHER, test("Fan", 5)), change(2), &BTreeMap::new());
    assert_eq!(names(&d.unwrap()), [row("Fan", 5), row("Pump", 2)]);
    let both = vec![row("Pump", 2), row("Pump (2)", 3)];
    let one_each =
        |t, s| vec![(Choice::Target, vec![row("Pump", t)]), (Choice::Source, vec![row("Pump", s)]), (Choice::RenumberSource, both.clone())];
    answered(&base, &change(2), &change(3), &one_each(2, 3));

    // Each added one of that name.
    let empty = Ledger::new(72);
    answered(&empty, &create(PUMP, test("Pump", 2)), &create(OTHER, test("Pump", 3)), &one_each(2, 3));
    let (_, d) = merged(&empty, create(PUMP, test("Pump", 2)), create(OTHER, test("Pump", 2)), &BTreeMap::new());
    assert_eq!(names(&d.unwrap()), [row("Pump", 2)], "the same one is one");

    // Of the setup there is one.
    let setup = |content| of(AttachmentKind::SimulationSetup, "Setup", content);
    let one = [(Choice::Target, vec![row("Setup", 2)]), (Choice::Source, vec![row("Setup", 3)])];
    answered(&empty, &create(PUMP, setup(2)), &create(OTHER, setup(3)), &one);
}
