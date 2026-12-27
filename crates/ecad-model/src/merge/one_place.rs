//! Locations and functions of one code: two entries with one code under one parent are one place, whatever their ids, and
//! a project never holds both.
//!
//! An entry one side added takes the id of the other side's entry of that code, wherever its side names it, before the
//! sides are compared: what is left is an ordinary merge of one entry. Only its own side can name an added entry, so
//! nothing else changes. Two entries that were there before the fork stay two, and [`ask_whose_code`] asks.

use std::collections::BTreeMap;

use crate::document::book::Place;
use crate::document::project::designation;
use crate::naming::id::{EnclosureId, FunctionId, LocationId};
use crate::objects::bom::{BomGroup, BomRowId};
use crate::objects::checks::About;
use crate::{Document, ListEntry};

use super::state::*;

/// The sides with their entries of one code made one: a side is `None` when it stays as it is.
#[derive(Default)]
pub(super) struct OnePlace {
    pub(super) target: Option<Document>,
    pub(super) source: Option<Document>,
    /// The entries made one, by their full designations.
    pub(super) joined: Vec<String>,
    /// Entries that cannot be one, in words.
    pub(super) problems: Vec<String>,
}

/// The ids that go and the ids they become.
type Ids<I> = BTreeMap<I, I>;

/// What `inp`'s sides are with their entries of one code made one.
pub(super) fn of(inp: &Inputs<'_>) -> OnePlace {
    let mut out = OnePlace::default();
    if !inp.scope.project {
        return out;
    }
    let (a, t, s) = (inp.ancestor, inp.target, inp.source);
    let mut locations = [Ids::new(), Ids::new()];
    let mut functions = [Ids::new(), Ids::new()];
    // The source's added entries against the target's, then the target's against the source's.
    for (i, (own, other)) in [(s, t), (t, s)].into_iter().enumerate() {
        let [first, second] = &mut locations;
        let (ids, gone) = if i == 0 { (first, &Ids::new()) } else { (second, &*first) };
        let housed = |d: &Document, id: LocationId| enclosure_at(d, id).is_some();
        let twice = |mine: LocationId, theirs: LocationId| housed(own, mine) && housed(other, theirs);
        for id in pair(&a.project.locations, &own.project.locations, &other.project.locations, gone, twice, ids) {
            let code = designation(&own.project.locations, id).unwrap_or_default();
            out.problems.push(format!(
                "{code} is on both branches, each with an enclosure of its own, and a location has one: delete one of them on its branch first."
            ));
        }
        let [first, second] = &mut functions;
        let (ids, gone) = if i == 0 { (first, &Ids::new()) } else { (second, &*first) };
        pair(&a.project.functions, &own.project.functions, &other.project.functions, gone, |_, _| false, ids);
        let (ids, functions) = (&locations[i], &functions[i]);
        out.joined.extend(tops(&own.project.locations, ids));
        out.joined.extend(tops(&own.project.functions, functions));
        if !(ids.is_empty() && functions.is_empty()) {
            let mut d = own.clone();
            rename(&mut d, other, ids, functions);
            *(if i == 0 { &mut out.source } else { &mut out.target }) = Some(d);
        }
    }
    out
}

fn enclosure_at(d: &Document, at: LocationId) -> Option<EnclosureId> {
    d.enclosures.iter().find(|(_, e)| e.location == at).map(|(id, _)| *id)
}

fn same_code<I>(x: &ListEntry<I>, y: &ListEntry<I>) -> bool {
    x.code.as_str().to_uppercase() == y.code.as_str().to_uppercase()
}

/// Note in `ids` each entry that `own` added since `a` and the entry of `other` it is: the same code under the same
/// parent. Not one of `gone`, which became another already, nor one `own` changed too. Answers those that `twice` keeps
/// apart.
fn pair<I: Copy + Ord>(
    a: &[ListEntry<I>], own: &[ListEntry<I>], other: &[ListEntry<I>], gone: &Ids<I>, twice: impl Fn(I, I) -> bool, ids: &mut Ids<I>,
) -> Vec<I> {
    let find = |l: &[ListEntry<I>], id: I| l.iter().position(|e| e.id == id);
    let at = |l: &[ListEntry<I>], id: I| find(l, id).and_then(|i| l.get(i)).map(|e| (e.parent, e.code.clone()));
    let mut apart = Vec::new();
    // From the top down: what is under an entry made one is looked for under the one it became.
    let mut above: Vec<Option<I>> = vec![None];
    while let Some(parent) = above.pop() {
        for e in own.iter().filter(|e| e.parent == parent) {
            above.push(Some(e.id));
            if find(a, e.id).is_some() || find(other, e.id).is_some() {
                continue;
            }
            let under = e.parent.map(|p| ids.get(&p).copied().unwrap_or(p));
            let Some(is) = other.iter().find(|x| x.parent == under && same_code(x, e) && !gone.contains_key(&x.id)) else { continue };
            if at(own, is.id) != at(a, is.id) {
                continue;
            }
            if twice(e.id, is.id) {
                apart.push(e.id);
            } else {
                ids.insert(e.id, is.id);
            }
        }
    }
    apart
}

/// The entries `ids` renames, by their full designations, but those under another it renames.
fn tops<I: Copy + Ord>(list: &[ListEntry<I>], ids: &Ids<I>) -> Vec<String> {
    let top = |e: &&ListEntry<I>| ids.contains_key(&e.id) && !e.parent.is_some_and(|p| ids.contains_key(&p));
    list.iter().filter(top).filter_map(|e| designation(list, e.id)).collect()
}

/// `list` with the entries of `ids` under the ids they become, each reading as `other`'s does.
fn rename_list<I: Copy + Ord>(list: &mut Vec<ListEntry<I>>, other: &[ListEntry<I>], ids: &Ids<I>) {
    let mut out: BTreeMap<I, ListEntry<I>> = list.iter().filter(|e| !ids.contains_key(&e.id)).map(|e| (e.id, e.clone())).collect();
    for e in list.iter() {
        let Some(is) = ids.get(&e.id).and_then(|id| other.iter().find(|x| x.id == *id)) else { continue };
        let mut one = ListEntry { descriptions: out.get(&is.id).map(|x| x.descriptions.clone()).unwrap_or_default(), ..is.clone() };
        one.descriptions.extend(e.descriptions.clone());
        out.insert(is.id, one);
    }
    for e in out.values_mut() {
        become_one(&mut e.parent, ids);
    }
    *list = out.into_values().collect();
}

fn become_one<I: Copy + Ord>(id: &mut Option<I>, ids: &Ids<I>) {
    if let Some(is) = id.and_then(|x| ids.get(&x)) {
        *id = Some(*is);
    }
}

fn place<I: Copy + Ord>(p: &mut Place<I>, ids: &Ids<I>) {
    match p {
        Place::Unset => {}
        Place::Manual(id) | Place::Proposed(id) => {
            if let Some(is) = ids.get(id) {
                *id = *is;
            }
        }
    }
}

/// Name `locations` and `functions` by the ids they become, wherever `d` names one.
fn rename(d: &mut Document, other: &Document, locations: &Ids<LocationId>, functions: &Ids<FunctionId>) {
    rename_list(&mut d.project.locations, &other.project.locations, locations);
    rename_list(&mut d.project.functions, &other.project.functions, functions);
    let both = |l: &mut Option<LocationId>, f: &mut Option<FunctionId>| {
        become_one(l, locations);
        become_one(f, functions);
    };
    both(&mut d.project.location, &mut d.project.function);
    for x in d.devices.values_mut() {
        place(&mut x.location, locations);
        place(&mut x.function, functions);
        for l in x.part_locations.values_mut() {
            *l = locations.get(l).copied().unwrap_or(*l);
        }
    }
    for p in d.pages.values_mut() {
        both(&mut p.location, &mut p.function);
    }
    for x in d.aids.values_mut() {
        if let crate::Aid::Box(b) = x {
            both(&mut b.location, &mut b.function);
        }
    }
    for x in d.loose_parts.values_mut() {
        both(&mut x.location, &mut x.function);
    }
    for x in d.cables.values_mut() {
        for e in [&mut x.ends.from, &mut x.ends.to] {
            both(&mut e.location, &mut e.function);
        }
    }
    for x in d.enclosures.values_mut() {
        x.location = locations.get(&x.location).copied().unwrap_or(x.location);
    }
    let group = |r: BomRowId| {
        let group = match r.group {
            BomGroup::Location(mut l) => {
                become_one(&mut l, locations);
                BomGroup::Location(l)
            }
            BomGroup::Function(mut f) => {
                become_one(&mut f, functions);
                BomGroup::Function(f)
            }
            g @ (BomGroup::Project | BomGroup::DeviceType(_) | BomGroup::Supplier(_)) => g,
        };
        BomRowId { group, ..r }
    };
    d.bom_orders = std::mem::take(&mut d.bom_orders).into_iter().map(|(r, o)| (group(r), o)).collect();
    let about = |x: About| match x {
        About::Location(l) => About::Location(locations.get(&l).copied().unwrap_or(l)),
        About::Function(f) => About::Function(functions.get(&f).copied().unwrap_or(f)),
        x => x,
    };
    d.ignored = std::mem::take(&mut d.ignored)
        .into_iter()
        .map(|(mut f, i)| {
            f.about = f.about.into_iter().map(about).collect();
            f.about.sort_unstable();
            (f, i)
        })
        .collect();
}

/// Two entries of `out` that were in the ancestor, and that the sides gave one code under one parent: one conflict asks
/// whose stays; the other entry goes back to the code and the place it had.
pub(super) fn ask_whose_code<I: Copy + Ord>(ctx: &mut Ctx<'_, '_>, obj: Obj, what: &str, [a, t, s]: [&[ListEntry<I>]; 3], out: &mut [ListEntry<I>]) {
    let find = |l: &[ListEntry<I>], id: I| l.iter().find(|e| e.id == id).cloned();
    let moved = |l: &[ListEntry<I>], was: &ListEntry<I>| find(l, was.id).is_some_and(|e| e.parent != was.parent || !same_code(&e, was));
    for i in 0..out.len() {
        let Some(x) = out.get(i).cloned() else { continue };
        let Some(y) = out.iter().skip(i + 1).find(|y| y.parent == x.parent && same_code(y, &x)).cloned() else { continue };
        let (Some(x), Some(y)) = (find(a, x.id), find(a, y.id)) else { continue };
        // Which of the two each side brought here.
        let (ours, theirs) = match (moved(t, &x), moved(s, &x), moved(t, &y), moved(s, &y)) {
            (true, false, false, true) => (x, y),
            (false, true, true, false) => (y, x),
            _ => continue,
        };
        let name = |l: &[ListEntry<I>], id: I| designation(l, id).unwrap_or_default();
        let (on_t, on_s) = (name(t, ours.id), name(s, theirs.id));
        let c = Conflict {
            id: format!("rule/{what}/{on_t}"),
            kind: ConflictKind::Value,
            drop_unconnects: false,
            object: obj,
            what: format!("Two {what}s are now {on_t} \u{b7} the other gets its old code back"),
            target: format!("{} is now {on_t}", name(a, ours.id)),
            source: format!("{} is now {on_s}", name(a, theirs.id)),
            choices: vec![Choice::Target, Choice::Source],
            chosen: None,
        };
        let back = if matches!(ctx.ask(c), Some(Choice::Source)) { ours } else { theirs };
        if let Some(e) = out.iter_mut().find(|e| e.id == back.id) {
            (e.parent, e.code) = (back.parent, back.code);
        }
    }
}
