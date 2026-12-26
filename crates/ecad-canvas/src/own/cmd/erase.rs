// Adapted from CADCraft, Copyright (c) 2026 ArtCraft Team and the CADCraft contributors, MIT OR Apache-2.0.
//! ERASE, and OOPS that brings back what it took.

use std::collections::HashMap;
use std::sync::Arc as Shared;

use serde_json::{Value, json};

use super::params::targets;
use super::select::{is_locked, say_if_all_locked};
use super::then::{SelectThen, Then, finished};
use crate::own::doc::{Drawing, Entity, EntityKind, EntityStore, Handle};
use crate::own::session::{Accept, CommandSpec, Input, Prompt, Result, Session, Step};

pub(super) fn specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec::new("erase", "Erase", run)
            .menu(&["Modify", "Erase"])
            .alias(&["e", "delete"])
            .params("{handles?: [hex]} (default: selection)")
            .interactive(|_| Ok(Box::new(SelectThen::new(Erase)))),
        CommandSpec::new("oops", "Oops", oops).params("{} (brings back what the last ERASE took)"),
    ]
}

/// A shape that was erased, and the shapes just under and over it then.
#[derive(Clone, Debug)]
pub(in crate::own) struct Taken {
    entity: Shared<Entity>,
    below: Option<Handle>,
    above: Option<Handle>,
}

/// Erases the shapes that are not on a locked layer, keeps them for OOPS, and gives how many. When all are locked it is said.
pub(super) fn erase(s: &mut Session, shapes: &[Handle]) -> Result<usize> {
    say_if_all_locked(s, shapes)?;
    let d = s.doc_mut()?;
    // Every neighbour is looked up before anything goes: neighbours may go together.
    let mut free = Vec::with_capacity(shapes.len());
    for h in shapes.iter().copied().filter(|h| !is_locked(d, *h)) {
        free.extend(d.model.neighbours(h).map(|near| (h, near)));
    }
    let mut taken = Vec::with_capacity(free.len());
    for (h, (below, above)) in free {
        taken.extend(d.remove_entity(h).map(|entity| Taken { entity, below, above }));
    }
    let gone = taken.len();
    if gone > 0 {
        s.state_mut()?.erased = taken;
    }
    s.set_selection(Vec::new());
    Ok(gone)
}

struct Erase;

impl Then for Erase {
    fn name(&self) -> &'static str {
        "ERASE"
    }
    fn begin(&mut self, s: &mut Session, shapes: &[Handle]) -> Result<Step> {
        erase(s, shapes)?;
        finished(s)
    }
    fn prompt(&self, _s: &Session) -> Prompt {
        Prompt::new("", Accept::POINT)
    }
    fn input(&mut self, _s: &mut Session, _shapes: &[Handle], _i: Input) -> Result<Step> {
        Ok(Step::Done)
    }
}

fn run(s: &mut Session, p: &Value) -> Result<Value> {
    let shapes = targets(s, p)?;
    Ok(json!({ "erased": erase(s, &shapes)? }))
}

fn oops(s: &mut Session, _p: &Value) -> Result<Value> {
    let taken = s.state()?.erased.clone();
    let d = s.doc()?;
    let back: Vec<usize> = (0..taken.len()).filter(|i| taken.get(*i).is_some_and(|t| can_return(d, &t.entity))).collect();
    // With nothing to bring back the drawing is left alone: no undo step.
    if !back.is_empty() {
        restore(s.doc_mut()?, &taken, &back);
    }
    Ok(json!({ "restored": back.len() }))
}

/// Not when it is there already, when an undo has gone back to before it was made, or when its layer or block is gone.
fn can_return(d: &Drawing, e: &Entity) -> bool {
    let block = match &e.kind {
        EntityKind::Insert(i) => d.block(&i.block).is_some(),
        _ => true,
    };
    let given_out = e.handle.0 < d.next_handle().0;
    let in_block = d.blocks.values().any(|b| b.entities.contains(e.handle));
    given_out && block && !in_block && d.entity(e.handle).is_none() && d.layer(&e.common.layer).is_some()
}

/// Puts the shapes `back` back where they were in the drawing order. Shapes that lay on each other come back from the lowest
/// up, so each finds the one under it.
fn restore(d: &mut Drawing, taken: &[Taken], back: &[usize]) {
    let index: HashMap<Handle, &Taken> = taken.iter().map(|t| (t.entity.handle, t)).collect();
    let over: HashMap<Handle, &Taken> = taken.iter().filter_map(|t| Some((t.below.filter(|b| index.contains_key(b))?, t))).collect();
    let returning: std::collections::HashSet<Handle> = back.iter().filter_map(|i| taken.get(*i)).map(|t| t.entity.handle).collect();
    for lowest in taken.iter().filter(|t| t.below.is_none_or(|b| !index.contains_key(&b))) {
        let mut next = Some(lowest);
        while let Some(t) = next {
            let h = t.entity.handle;
            if returning.contains(&h) && !d.model.contains(h) {
                put_back(&mut d.model, &index, t);
            }
            next = over.get(&h).copied();
        }
    }
}

/// Over the nearest shape that was under it and is here; when those are gone, under the nearest that was over it; else on top.
fn put_back(store: &mut EntityStore, index: &HashMap<Handle, &Taken>, t: &Taken) {
    let h = t.entity.handle;
    let below = nearest(store, index, t.below, |t| t.below);
    let above = nearest(store, index, t.above, |t| t.above);
    let lowest = store.iter().next().map(|e| e.handle);
    store.push(Entity::clone(&t.entity));
    match (below, above) {
        (Some(Some(b)), _) => store.move_next_to(h, b, true),
        // It was the lowest of all.
        (Some(None), _) => lowest.is_some_and(|l| store.move_next_to(h, l, false)),
        (None, Some(Some(a))) => store.move_next_to(h, a, false),
        _ => true,
    };
}

/// From `h`, past shapes that were erased with it, to the first that is here: `Some(None)` when there was none that way,
/// `None` when it is gone.
fn nearest(
    store: &EntityStore, index: &HashMap<Handle, &Taken>, mut h: Option<Handle>, step: fn(&Taken) -> Option<Handle>,
) -> Option<Option<Handle>> {
    for _ in 0..=index.len() {
        let Some(x) = h else { return Some(None) };
        if store.contains(x) {
            return Some(Some(x));
        }
        h = step(index.get(&x)?);
    }
    None
}
