//! What a step is (an edit, a Restore, an undo, a redo, a merge) is a word of its record, and both views show it.

use std::time::Duration;

use ecad_inspector::source::{FileSource, Source, VerifyState};
use ecad_model::*;
use serde_json::{Value, json};

use crate::common::*;

fn ok(v: &Value) -> &Value {
    v.get("ok").unwrap_or_else(|| panic!("{v}"))
}

#[test]
fn a_restore_and_a_merge_are_said_in_both_views() {
    let mut l = Ledger::new(9);
    let mut ids = IdAllocator::seeded(9);
    let page: PageId = ids.fresh();
    let layer: LayerId = ids.fresh();
    let add = |id: LayerId, name: &str| Op::AddLayer { id, layer: Layer { name: name.parse().unwrap() } };
    l.commit(Author::User, "New project", vec![Op::AddPage { id: page, page: Page::titled("1").unwrap(), index: 0 }, add(layer, "0")]).unwrap();
    let later: LayerId = ids.fresh();
    l.commit(Author::User, "Restore \"by its label only\"", vec![add(later, "A")]).unwrap();
    let back = vec![Op::RemoveLayer { id: later, layer: Layer { name: "A".parse().unwrap() } }];
    l.commit_restore(Author::User, "Back to step 1", back, None, Passes::default()).unwrap();
    l.undo(Author::User).unwrap();
    l.redo(Author::User).unwrap();
    let source_head = StepPoint { seq: 4, chain: [7; 32] };
    let ancestor = BranchPoint { branch: [1; 16], seq: 1, chain: [2; 32] };
    let merge = TxKind::Merge { source: [3; 16], source_head, ancestor };
    l.commit_merge(Author::User, "From the other branch", merge, vec![add(ids.fresh(), "B")], None, Passes::default()).unwrap();

    let dir = TempDir::new("step-kinds");
    let f = FileSource::from_path(&written(&dir, &l));
    assert!(matches!(f.wait_verified(Duration::from_secs(60)), VerifyState::Done { .. }));
    let s = Some(&f as &dyn Source);
    let rows = ask(s, json!({"op": "rows", "table": "transactions", "count": 100}));
    let mut said: Vec<Value> = Vec::new();
    for r in ok(&rows)["rows"].as_array().unwrap() {
        let row = |form: &str| ask(s, json!({"op": "row", "table": "transactions", "key": r["key"], "form": form}));
        let readable = ok(&row("readable"))["decoded"]["record"].clone();
        let raw = row("raw");
        let hex = ok(&raw)["hex"].as_str().unwrap();
        let bytes: Vec<u8> = (0..hex.len()).step_by(2).map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap()).collect();
        let (_, unpacked) = ecad_inspector::text::decode_raw("transactions", &unhex(r["key"].as_str().unwrap()), &bytes).unwrap();
        assert_eq!(unpacked["record"], readable);
        let kind = &readable["kind"];
        said.push(kind.as_str().map_or_else(|| json!(kind.as_object().unwrap().keys().next().unwrap()), |k| json!(k)));
    }
    assert_eq!(said, ["edit", "edit", "restore", "undo", "redo", "merge"]);
}
