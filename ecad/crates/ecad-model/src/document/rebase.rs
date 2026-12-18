//! Two changes to one object within one edit, both planned from the document as it was before the edit: the later
//! op's recorded value is stale by the earlier op's change. The edit's journal ([`crate::document::ledger`]) gives
//! the later op the object as the edit has left it and merges the two changes field by field
//! ([`merge3`]); changes to the same field that differ are a conflict, and the edit is refused as before.
//!
//! # Semantics
//! - Only an edit rebases (a commit or a trial), never a merge or a replay of the log, and only an op whose object an
//!   earlier op of the same edit changed: a value made stale outside the edit is still refused.
//! - The recorded transaction holds the rebased op, so undo restores exactly.
//! - Plain values and lists are whole: two changes to one list (two splits of one route) conflict. A command that
//!   makes such changes shares them while planning (as the route edits of a fence do).

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value};

use super::op::{ObjectRef, Op};
use crate::Document;

/// The three-way merge of `ours` (the object as the edit has left it) and `theirs` (a later op's `after`), both changed
/// from `base` (that op's recorded `before`): a field only one side changed takes that side's value, a field both
/// changed alike keeps it, maps merge key by key. `None` when both changed a field differently, or a value does not
/// read as JSON.
pub(crate) fn merge3<T: Serialize + DeserializeOwned>(base: &T, ours: &T, theirs: &T) -> Option<T> {
    let (b, o, t) = (serde_json::to_value(base).ok()?, serde_json::to_value(ours).ok()?, serde_json::to_value(theirs).ok()?);
    serde_json::from_value(merge_value(Some(&b), Some(&o), Some(&t))?.unwrap_or(Value::Null)).ok()
}

/// One field merged: `Some(None)` absent, `None` a conflict.
fn merge_value(b: Option<&Value>, o: Option<&Value>, t: Option<&Value>) -> Option<Option<Value>> {
    if t == b || o == t {
        return Some(o.cloned());
    }
    if o == b {
        return Some(t.cloned());
    }
    let (Some(Value::Object(bm)), Some(Value::Object(om)), Some(Value::Object(tm))) = (b, o, t) else { return None };
    let mut out = Map::new();
    let keys: std::collections::BTreeSet<&String> = bm.keys().chain(om.keys()).chain(tm.keys()).collect();
    for k in keys {
        if let Some(v) = merge_value(bm.get(k), om.get(k), tm.get(k))? {
            out.insert(k.clone(), v);
        }
    }
    Some(Some(Value::Object(out)))
}

/// The object an op changes as a whole or in part, for telling whether two ops of one edit change the same one.
#[derive(Debug, PartialEq, Eq)]
enum Changed {
    Kind(&'static str, String),
    Property(ObjectRef),
}

fn changed(op: &Op) -> Option<Changed> {
    let k = |kind: &'static str, id: &dyn std::fmt::Display| Some(Changed::Kind(kind, id.to_string()));
    match op {
        Op::ModifyPage { id, .. } => k("page", id),
        Op::ModifyItem { id, .. } => k("item", id),
        Op::ModifyDevice { id, .. } | Op::SetDeviceDefinition { id, .. } => k("device", id),
        Op::ModifyConnectionPoint { id, .. } => k("connection point", id),
        Op::ModifyRepresentation { id, .. } => k("representation", id),
        Op::ModifyWire { id, .. } => k("wire", id),
        Op::ModifyRoute { id, .. } => k("route", id),
        Op::ModifyAid { id, .. } => k("aid", id),
        Op::ModifyLoosePart { id, .. } => k("loose part", id),
        Op::ModifyEnclosure { id, .. } => k("enclosure", id),
        Op::ModifyPanelItem { id, .. } => k("panel item", id),
        Op::ModifyCable { id, .. } => k("cable", id),
        Op::ModifyFolder { id, .. } => k("folder", id),
        Op::SetProperty { object, .. } => match object {
            ObjectRef::Device(id) => k("device", id),
            ObjectRef::Cable(id) => k("cable", id),
            ObjectRef::Wire(id) => k("wire", id),
            ObjectRef::Page(id) => k("page", id),
            o => Some(Changed::Property(*o)),
        },
        _ => None,
    }
}

/// `op` rebased onto `doc` after the edit's earlier ops `done`: its `before` the object as `doc` holds it now, its
/// `after` the merge of both changes. `None` when no earlier op changed that object, the op records the object as it
/// is, the object is gone, or the changes conflict.
pub(crate) fn rebased(doc: &Document, done: &[Op], op: &Op) -> Option<Op> {
    let me = changed(op)?;
    if !done.iter().any(|d| changed(d).as_ref() == Some(&me)) {
        return None;
    }
    macro_rules! whole {
        ($map:ident, $variant:ident, $id:expr, $before:expr, $after:expr) => {{
            let now = doc.$map.get($id)?;
            if now == $before {
                return None;
            }
            Some(Op::$variant { id: *$id, before: now.clone(), after: merge3($before, now, $after)? })
        }};
    }
    match op {
        Op::ModifyPage { id, before, after } => whole!(pages, ModifyPage, id, before, after),
        Op::ModifyItem { id, before, after } => whole!(items, ModifyItem, id, before, after),
        Op::ModifyDevice { id, before, after } => whole!(devices, ModifyDevice, id, before, after),
        Op::ModifyConnectionPoint { id, before, after } => whole!(connection_points, ModifyConnectionPoint, id, before, after),
        Op::ModifyRepresentation { id, before, after } => whole!(representations, ModifyRepresentation, id, before, after),
        Op::ModifyWire { id, before, after } => whole!(wires, ModifyWire, id, before, after),
        Op::ModifyRoute { id, before, after } => whole!(routes, ModifyRoute, id, before, after),
        Op::ModifyAid { id, before, after } => whole!(aids, ModifyAid, id, before, after),
        Op::ModifyLoosePart { id, before, after } => whole!(loose_parts, ModifyLoosePart, id, before, after),
        Op::ModifyEnclosure { id, before, after } => whole!(enclosures, ModifyEnclosure, id, before, after),
        Op::ModifyPanelItem { id, before, after } => whole!(panel_items, ModifyPanelItem, id, before, after),
        Op::ModifyCable { id, before, after } => whole!(cables, ModifyCable, id, before, after),
        Op::ModifyFolder { id, before, after } => whole!(folders, ModifyFolder, id, before, after),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::merge3;
    use std::collections::BTreeMap;

    fn map(kv: &[(&str, &str)]) -> BTreeMap<String, String> {
        kv.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
    }

    #[test]
    fn maps_merge_by_key_and_a_key_changed_two_ways_conflicts() {
        let base = map(&[("x", "0")]);
        let merged = merge3(&base, &map(&[("x", "0"), ("a", "1")]), &map(&[("b", "2")]));
        assert_eq!(merged, Some(map(&[("a", "1"), ("b", "2")])), "one side added a, the other removed x and added b");
        assert_eq!(merge3(&base, &map(&[("x", "1")]), &map(&[("x", "2")])), None);
        assert_eq!(merge3(&base, &map(&[("x", "1")]), &map(&[("x", "1")])), Some(map(&[("x", "1")])));
    }

    #[test]
    fn a_list_is_whole() {
        let base = vec![1, 2, 3];
        assert_eq!(merge3(&base, &vec![1, 2, 3, 4], &vec![0, 1, 2, 3]), None, "two changes to one list conflict");
        assert_eq!(merge3(&base, &vec![1, 2, 3, 4], &base), Some(vec![1, 2, 3, 4]));
    }
}
