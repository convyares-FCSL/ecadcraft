//! Built-in symbols embedded in an older version (docs/user/symbols.md, "Updating built-in symbols"): a demo whose
//! terminal blocks show an older terminal symbol lists it as out of date, by key and content hash, and Checks says so;
//! the update moves every copy to the library's current symbol in one step, and undo gives the older drawing back.

use ecad_electrical::symbols::catalogue;
use ecad_model::{DefinitionId, Item, ItemKind, Op};
use serde_json::{Value, json};

use crate::pages::project_panel::{doc, head, ok};
use crate::shell::on_the_demo::{H, demo};

/// The definitions the demo's terminal-block items use.
fn terminal_defs(h: &mut H) -> Vec<DefinitionId> {
    let d = doc(h);
    let mut out: Vec<DefinitionId> = d
        .items()
        .values()
        .filter_map(|i| match &i.kind {
            ItemKind::Symbol(s)
                if d.definitions().get(&s.definition).and_then(catalogue::of_definition).is_some_and(|x| x.key.to_string() == "terminal_block") =>
            {
                Some(s.definition)
            }
            _ => None,
        })
        .collect();
    out.sort();
    out.dedup();
    out
}

/// How many primitives the terminal-block copies draw, summed over the copies.
fn drawn(h: &mut H) -> usize {
    let d = doc(h);
    d.items()
        .values()
        .filter_map(|i| match &i.kind {
            ItemKind::Symbol(s) => {
                d.definitions().get(&s.definition).filter(|x| catalogue::of_definition(x).is_some_and(|x| x.key.to_string() == "terminal_block"))
            }
            _ => None,
        })
        .map(|def| def.graphics.len())
        .sum()
}

/// The demo with its terminal blocks moved to an older terminal symbol: the current one with a primitive fewer,
/// its own content hash, embedded in its place (as a project saved before the symbol changed holds it).
pub(crate) fn with_an_older_terminal(h: &mut H) -> DefinitionId {
    let d = doc(h);
    let current = terminal_defs(h);
    assert_eq!(current.len(), 1, "the demo embeds the terminal symbol once");
    let current = current[0];
    let mut older = d.definitions()[&current].clone();
    older.graphics.pop();
    let hash = ecad_file::definition_hash(&older).unwrap();
    if let Some(o) = older.origin.as_mut() {
        o.content_hash = hash;
    }
    let old: DefinitionId = DefinitionId(0x0ED0_0000_0000_0000_0000_0000_0000_0001);
    let mut ops = vec![Op::EmbedDefinition { id: old, definition: older }];
    for (id, item) in d.items().iter() {
        if let ItemKind::Symbol(s) = &item.kind
            && s.definition == current
        {
            let mut s2 = s.clone();
            s2.definition = old;
            ops.push(Op::ModifyItem { id: *id, before: item.clone(), after: Item { kind: ItemKind::Symbol(s2), ..item.clone() } });
        }
    }
    for (id, c) in d.devices().iter() {
        if c.definition == Some(current) {
            ops.push(Op::SetDeviceDefinition { id: *id, before: Some(current), after: Some(old) });
        }
    }
    ops.push(Op::RemoveDefinition { id: current, definition: d.definitions()[&current].clone() });
    let t = h.state_mut();
    let p = t.project().unwrap().clone();
    p.apply_ops(&mut t.cad.session, "a project saved before the terminal symbol changed", ops).unwrap();
    h.run_steps(2);
    old
}

/// Whether the Checks list has its out-of-date built-ins row.
fn checks_say_out_of_date(h: &mut H) -> bool {
    let v: Value = h.state_mut().cad.run("checks", json!({})).unwrap();
    v.to_string().contains("starter-out-of-date")
}

#[test]
fn an_older_embedded_terminal_symbol_is_listed_updated_in_one_step_and_undone() {
    let (_tmp, mut h, _) = demo("starter-update");
    let new_count = drawn(&mut h);
    let old = with_an_older_terminal(&mut h);
    let old_count = drawn(&mut h);
    assert!(old_count < new_count, "the older symbol draws less: {old_count} < {new_count}");

    // Listed by key and content hash.
    let list: Value = h.state_mut().cad.run("starterupdate", json!({"preview": true})).unwrap();
    let rows = list["stale"].as_array().cloned().unwrap_or_default();
    let row = rows.iter().find(|r| r["key"] == "terminal_block").unwrap_or_else(|| panic!("{list}"));
    assert_ne!(row["from"], row["to"], "{row}");
    assert!(row["copies"].as_u64().unwrap_or(0) > 0, "{row}");
    assert!(checks_say_out_of_date(&mut h), "Checks says so");

    // Updated: one step, the current symbol's drawing, the older one gone.
    let before = head(&mut h);
    h.state_mut().cad.run("starterupdate", json!({})).unwrap();
    h.run_steps(2);
    assert_eq!(head(&mut h), before + 1, "one step");
    assert_eq!(drawn(&mut h), new_count, "the library's drawing");
    assert!(!terminal_defs(&mut h).contains(&old), "no copy shows the older symbol");
    let again: Value = h.state_mut().cad.run("starterupdate", json!({"preview": true})).unwrap();
    assert!(again["stale"].as_array().is_none_or(Vec::is_empty), "nothing left out of date: {again}");
    assert!(!checks_say_out_of_date(&mut h), "and Checks no longer does");

    // Undo: the older drawing back.
    ok(&mut h, "u");
    h.run_steps(2);
    assert_eq!((drawn(&mut h), terminal_defs(&mut h)), (old_count, vec![old]));
}
