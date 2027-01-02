//! The kept nets equal a fresh build on projects drawn as people draw them: connectors and their mates, sub-parts,
//! terminals with levels and jumper bars, continuations, routes, and one point drawn on two pages; edited, undone,
//! redone, restored, refused, and merged from two branches.
//!
//! Each step is one transaction, its ops in a random order: a merge writes them in the order of the two states'
//! difference, never in the order they were drawn. After it the document's kept index and nets are compared with ones
//! built fresh; the same ops are also applied one at a time to a copy, compared after each. The fresh build is itself
//! compared with [`plain_nets`], which reads every pair of points and follows nothing.

use std::collections::{BTreeMap, BTreeSet};

use ecad_model::connectivity::jumper_bars::{BarEnd, JumperBar};
use ecad_model::merge::apply::plan;
use ecad_model::merge::state::{Choice, Inputs, Obj, RuleError, Scope};
use ecad_model::naming::tag::HighWater;
use ecad_model::objects::sub_part::PartOf;
use ecad_model::objects::wire::{NumberKind, WireNumber};
use ecad_model::{
    Aid, AidId, Author, BranchPoint, Color, ConnectionPoint, ConnectionPointDef, ConnectionPointId, Definition, DefinitionId, Device, DeviceId,
    DeviceType, Document, Form, IdAllocator, Item, ItemId, ItemKind, Layer, LayerId, Ledger, Op, Page, PageId, PartRole, Placement, Pt,
    Representation, RepresentationId, Role, Route, RouteEnd, RouteId, StepPoint, Style, Subject, SymbolInstance, TxKind, Wire,
};

use crate::document::incremental::Rng;

const PAGES: [PageId; 2] = [PageId(1), PageId(2)];
const LAYER: LayerId = LayerId(3);
/// Two connectors (the second a sub-part of the relay), a strip and a relay.
const CONNECTORS: [DeviceId; 2] = [DeviceId(10), DeviceId(11)];
const STRIP: DeviceId = DeviceId(12);
const RELAY: DeviceId = DeviceId(13);

/// The symbols: ID, the keys it bridges inside.
const SYMBOLS: [(DefinitionId, &[&[&str]]); 10] = [
    (DefinitionId(20), &[]),
    (DefinitionId(21), &[&[".s", ".p"]]),
    (DefinitionId(22), &[&[".s", ".p"]]),
    (DefinitionId(23), &[]),
    (DefinitionId(24), &[&[".1.1", ".2.1"]]),
    (DefinitionId(25), &[&[".1.1", ".2.1", ".3.1"]]),
    (DefinitionId(26), &[&[".2.1", ".3.1"], &[".1.1", ".1.2"]]),
    (DefinitionId(27), &[&["1", "2"]]),
    (DefinitionId(28), &[&["2", "3"]]),
    (DefinitionId(29), &[&["1", ".s"]]),
];

fn definition(bridges: &[&[&str]]) -> Definition {
    let point = |k: &str| ConnectionPointDef {
        key: k.parse().unwrap(),
        label: None,
        at: Pt::new(0.0, 0.0),
        accepts: Default::default(),
        polarity: None,
        role: None,
        earth: None,
    };
    Definition {
        connection_points: ["1", "2", "3"].map(point).to_vec(),
        bridges: bridges.iter().map(|g| g.iter().map(|k| k.parse().unwrap()).collect()).collect(),
        ..Definition::new("d".parse().unwrap())
    }
}

fn point(owner: impl Into<ecad_model::ConnectionPointOwner>, key: Option<&str>, label: Option<&str>) -> ConnectionPoint {
    ConnectionPoint {
        owner: owner.into(),
        label: label.map(|l| l.parse().unwrap()),
        key: key.map(|k| k.parse().unwrap()),
        accepts: Default::default(),
        polarity: None,
        protective_earth: false,
        not_used: false,
        heading: None,
        seat: None,
        test_pulse: None,
        role: None,
    }
}

fn continuation(name: Option<&str>) -> Aid {
    Aid::Continuation { name: name.map(|n| n.parse().unwrap()), caption: None, direction: None, link: None }
}

/// What a net holds: its points, wires and routes.
type Members = BTreeSet<(u8, u128)>;

/// The nets of `doc` worked out the slow and plain way from what joins a net (docs/design/nets.md), sharing no code with
/// the build: each two things joined are put in one group, whichever of them it is read from.
fn plain_nets(doc: &Document) -> BTreeSet<Members> {
    let (point, wire, route) = (|t: &ConnectionPointId| (0, t.0), |w: &ecad_model::WireId| (1, w.0), |r: &RouteId| (2, r.0));
    let bars = doc.devices().iter().filter_map(|(id, d)| match &d.device_type {
        DeviceType::TerminalStrip(s) => Some(s.jumper_bars.keys().map(|n| (3, (id.0 << 32) | u128::from(*n)))),
        _ => None,
    });
    let things = doc.connection_points().keys().map(point).chain(doc.wires().keys().map(wire)).chain(doc.routes().keys().map(route));
    let mut nets: Vec<Members> = things.chain(bars.flatten()).map(|x| Members::from([x])).collect();
    let mut join = |a: (u8, u128), b: (u8, u128)| {
        let at = |nets: &[Members], x| nets.iter().position(|n| n.contains(&x));
        // An end on something that is not there (part-way through a step) joins nothing.
        if let (Some(i), Some(j)) = (at(&nets, a), at(&nets, b))
            && i != j
        {
            let gone = nets.remove(i.max(j));
            nets[i.min(j)].extend(gone);
        }
    };
    for (id, w) in doc.wires() {
        w.ends.iter().for_each(|t| join(wire(id), point(t)));
    }
    for (id, r) in doc.routes() {
        for e in &r.ends {
            match e {
                RouteEnd::Point(t) => join(route(id), point(t)),
                RouteEnd::On { route: other, .. } => join(route(id), route(other)),
                RouteEnd::Free => {}
            }
        }
    }
    let name = |x: &ConnectionPoint| x.owner.aid().and_then(|a| doc.aids().get(&a)?.continuation_name().map(|n| n.as_str().trim().to_uppercase()));
    let key = |x: &ConnectionPoint| x.key.as_ref().map(ToString::to_string).unwrap_or_default();
    // Whether definition `d` joins keys `a` and `b` inside.
    let inside = |d: DefinitionId, a: &str, b: &str| {
        let has = |g: &[ecad_model::PointKey], k: &str| g.iter().map(ToString::to_string).any(|x| x == k);
        a != b && doc.definitions().get(&d).is_some_and(|d| d.bridges.iter().any(|g| has(g, a) && has(g, b)))
    };
    // The definitions of the symbols that show point `t`.
    let shown_by = |t: &ConnectionPointId| -> Vec<DefinitionId> {
        let items = doc.representations().values().filter(|r| r.connection_points.contains_key(t)).flat_map(|r| &r.items);
        items
            .filter_map(|i| match &doc.items().get(i)?.kind {
                ItemKind::Symbol(s) => Some(s.definition),
                ItemKind::Primitive(_) => None,
            })
            .collect()
    };
    for (t, x) in doc.connection_points() {
        for (u, y) in doc.connection_points().iter().filter(|(u, y)| t < *u && y.owner == x.owner) {
            let (a, b) = (key(x), key(y));
            // A level or a side of a position, not a point of the device's own symbol.
            let (at_a, at_b) = (a.starts_with('.'), b.starts_with('.'));
            let own = x.device().and_then(|d| doc.devices().get(&d)?.definition);
            let by_device = own.is_some_and(|d| inside(d, &a, &b)) && !(at_a && at_b);
            let by = |t: &ConnectionPointId| shown_by(t).into_iter().any(|d| inside(d, &a, &b));
            if by_device || (x.label == y.label && ((at_a && by(t)) || (at_b && by(u)))) {
                join(point(t), point(u));
            }
        }
        for (u, y) in doc.connection_points().iter().filter(|(u, _)| t < *u) {
            if name(x).is_some_and(|n| !n.is_empty() && name(y) == Some(n)) {
                join(point(t), point(u));
            }
        }
    }
    for (id, d) in doc.devices() {
        let DeviceType::TerminalStrip(s) = &d.device_type else { continue };
        // The ends a jumper bar names: a position, a level of it and a clamp of that level.
        type Place = (String, u32, u8);
        let label_of = |e: &BarEnd| s.blocks().find(|(i, _)| *i == e.item).map(|(_, b)| b.label.to_string());
        let names = |j: &JumperBar, (p, level, clamp): &Place| {
            j.ends.iter().any(|e| u32::from(e.level) == *level && e.clamp == *clamp && label_of(e).as_ref() == Some(p))
        };
        let place = |label: &str, key: &str| -> Option<Place> {
            let mut n = key.strip_prefix('.')?.split('.');
            Some((label.to_string(), n.next()?.parse().ok()?, n.next().map_or(Some(1), |c| c.parse().ok())?))
        };
        // Two bars at one place meet there, whether or not a point is drawn at it.
        let bars: Vec<((u8, u128), &JumperBar)> = s.jumper_bars.iter().map(|(n, j)| ((3, (id.0 << 32) | u128::from(*n)), j)).collect();
        let written = bars.iter().flat_map(|(_, j)| j.ends.iter().filter_map(label_of));
        for label in written.chain(["1", "2", "3"].map(String::from)).collect::<BTreeSet<_>>() {
            for (level, clamp) in (1..=3).flat_map(|l| [(l, 1), (l, 2)]) {
                let here: Vec<_> = bars.iter().filter(|(_, j)| names(j, &(label.clone(), level, clamp))).collect();
                here.windows(2).for_each(|w| join(w[0].0, w[1].0));
            }
        }
        for (t, x) in doc.connection_points().iter().filter(|(_, x)| x.device() == Some(*id)) {
            let (Some(label), k) = (x.label.as_deref(), key(x)) else { continue };
            // Its own place, and the levels a symbol showing it joins to it inside.
            let levels = [".1.1", ".1.2", ".2.1", ".3.1"].into_iter().filter(|l| *l == k || shown_by(t).into_iter().any(|d| inside(d, &k, l)));
            for at in levels.filter_map(|l| place(label, l)) {
                bars.iter().filter(|(_, j)| names(j, &at)).for_each(|(b, _)| join(point(t), *b));
            }
        }
    }
    let real = |n: Members| n.into_iter().filter(|(kind, _)| *kind != 3).collect::<Members>();
    nets.into_iter().map(real).filter(|n| !n.is_empty()).collect()
}

/// Whether `doc`'s kept index and nets are a fresh build's, and its nets the ones worked out plainly.
fn right(doc: &Document) -> Result<(), String> {
    doc.check_index().map_err(|e| e.to_string())?;
    let kept: BTreeSet<Members> = doc
        .connectivity()
        .nets()
        .map(|(_, n)| {
            let points = n.connection_points.iter().map(|t| (0, t.0));
            points.chain(n.wires.iter().map(|w| (1, w.0))).chain(n.routes.iter().map(|r| (2, r.0))).collect::<Members>()
        })
        .filter(|n| !n.is_empty())
        .collect();
    let plain = plain_nets(doc);
    if kept == plain {
        return Ok(());
    }
    let extra = |a: &BTreeSet<Members>, b: &BTreeSet<Members>| a.difference(b).cloned().collect::<Vec<_>>();
    Err(format!("the fresh build is wrong: it has {:x?}, plainly worked out {:x?}", extra(&kept, &plain), extra(&plain, &kept)))
}

/// What the runs did, so a run that stops reaching something fails.
#[derive(Default, Debug)]
struct Tally {
    kept: usize,
    refused: usize,
    undone: usize,
    restored: usize,
    merged: usize,
    /// Merges that made two nets of main one.
    merged_joining: usize,
    ops: BTreeSet<&'static str>,
}

struct Drawer {
    rng: Rng,
    ids: IdAllocator,
}

impl Drawer {
    fn new(seed: u64) -> Self {
        Drawer { rng: Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1), ids: IdAllocator::seeded(seed) }
    }

    fn one<'a, T>(&mut self, v: &'a [T]) -> &'a T {
        &v[self.rng.below(v.len())]
    }

    fn shuffle<T>(&mut self, v: &mut [T]) {
        for i in (1..v.len()).rev() {
            v.swap(i, self.rng.below(i + 1));
        }
    }

    /// The definition `id` embedded, when the project has not got it.
    fn embed(&self, doc: &Document, id: DefinitionId, ops: &mut Vec<Op>) {
        if !doc.definitions().contains_key(&id) {
            let bridges = SYMBOLS.iter().find(|s| s.0 == id).unwrap().1;
            ops.push(Op::EmbedDefinition { id, definition: definition(bridges) });
        }
    }

    /// A symbol of a device drawn: some keys of one position, each an existing point (perhaps drawn already) or a new one.
    fn symbol(&mut self, doc: &Document) -> Vec<Op> {
        let (device, symbols, keys): (DeviceId, &[usize], &[&[&str]]) = match self.rng.below(5) {
            0 | 1 => (*self.one(&CONNECTORS), &[0, 1, 1, 2, 3, 9], &[&[".s"], &[".p"], &[".s", ".p"]]),
            2 | 3 => (STRIP, &[0, 4, 4, 5, 6], &[&[".1.1"], &[".2.1"], &[".1.1", ".2.1"], &[".1.1", ".2.1", ".3.1"], &[".1.1", ".1.2"]]),
            _ => (RELAY, &[7, 8, 9], &[&["1", "2", "3"], &["1"], &["2"], &["1", ".s"]]),
        };
        let (symbol, keys) = (SYMBOLS[*self.one(symbols)].0, *self.one(keys));
        let (label, page) = (*self.one(&["1", "2", "3"]), *self.one(&PAGES));
        self.draw(doc, device, symbol, keys, label, page)
    }

    /// Symbol `symbol` of `device` drawn on `page`, showing its points `keys` at position `label`.
    fn draw(&mut self, doc: &Document, device: DeviceId, symbol: DefinitionId, keys: &[&str], label: &str, page: PageId) -> Vec<Op> {
        let mut ops = Vec::new();
        self.embed(doc, symbol, &mut ops);
        let mut shown = BTreeMap::new();
        for k in keys {
            let new = point(device, Some(k), Some(label));
            let there: Vec<ConnectionPointId> = doc.connection_points_of(device).filter(|(_, x)| **x == new).map(|(t, _)| t).collect();
            let t = if there.is_empty() || self.rng.chance(40) {
                let t = self.ids.fresh();
                ops.push(Op::AddConnectionPoint { id: t, connection_point: new });
                t
            } else {
                *self.one(&there)
            };
            shown.insert(t, Pt::new(0.0, 0.0));
        }
        let item: ItemId = self.ids.fresh();
        ops.push(Op::AddItem { id: item, item: placed(page, symbol) });
        ops.push(Op::LinkRepresentation {
            id: self.ids.fresh(),
            rep: Representation {
                texts: Default::default(),
                description: None,
                subject: Subject::Device(device),
                page,
                form: Form::Symbol,
                role: Role::Part(PartRole::Other),
                items: vec![item],
                connection_points: shown,
                locked: false,
                draws: Default::default(),
            },
        });
        ops
    }

    fn rep(&mut self, doc: &Document) -> Option<(RepresentationId, Representation)> {
        let all: Vec<_> = doc.representations().iter().collect();
        (!all.is_empty()).then(|| *self.one(&all)).map(|(id, r)| (*id, r.clone()))
    }

    /// A symbol erased, its points with it or left on the device; the symbol leaves the project when nothing uses it.
    fn erase(&mut self, doc: &Document) -> Vec<Op> {
        let Some((id, rep)) = self.rep(doc) else { return Vec::new() };
        let item = rep.items[0];
        let ItemKind::Symbol(s) = &doc.items()[&item].kind else { return Vec::new() };
        let mut ops = vec![Op::RemoveItem { id: item, item: doc.items()[&item].clone() }];
        if doc.items_using(s.definition).len() == 1 && doc.components_using(s.definition).is_empty() {
            ops.push(Op::RemoveDefinition { id: s.definition, definition: doc.definitions()[&s.definition].clone() });
        }
        for t in rep.connection_points.keys() {
            if self.rng.chance(60) && doc.representations_showing(*t).count() == 1 {
                self.remove_point(doc, *t, &mut ops);
            }
        }
        ops.push(Op::UnlinkRepresentation { id, rep });
        ops
    }

    /// Point `t` removed with what ends on it.
    fn remove_point(&self, doc: &Document, t: ConnectionPointId, ops: &mut Vec<Op>) {
        ops.push(Op::RemoveConnectionPoint { id: t, connection_point: doc.connection_points()[&t].clone() });
        let mut push = |op: Op| {
            if !ops.contains(&op) {
                ops.push(op);
            }
        };
        for (w, _) in doc.ends_at(t) {
            push(Op::DeleteWire { id: w, wire: doc.wires()[&w].clone() });
        }
        let mut routes: Vec<RouteId> = doc.routes_at(t).collect();
        // Routes may land on each other in a ring.
        let mut seen = BTreeSet::new();
        while let Some(r) = routes.pop() {
            if !seen.insert(r) {
                continue;
            }
            routes.extend(doc.tees_of(r));
            push(Op::RemoveRoute { id: r, route: doc.routes()[&r].clone() });
        }
    }

    /// A symbol swapped for another in place, or what it shows changed.
    fn redraw(&mut self, doc: &Document) -> Vec<Op> {
        let Some((id, before)) = self.rep(doc) else { return Vec::new() };
        let mut ops = Vec::new();
        if self.rng.chance(50) {
            let (item, to) = (before.items[0], self.one(&SYMBOLS).0);
            self.embed(doc, to, &mut ops);
            ops.push(Op::ModifyItem { id: item, before: doc.items()[&item].clone(), after: placed(before.page, to) });
            return ops;
        }
        let Subject::Device(device) = before.subject else { return ops };
        let mut after = before.clone();
        let points: Vec<ConnectionPointId> = doc.connection_points_of(device).map(|(t, _)| t).collect();
        for t in points {
            if self.rng.chance(40) && after.connection_points.remove(&t).is_none() {
                after.connection_points.insert(t, Pt::new(0.0, 0.0));
            }
        }
        if after != before && !after.connection_points.is_empty() {
            ops.push(Op::ModifyRepresentation { id, before, after });
        }
        ops
    }

    /// A device's record changed: its jumper bars, its own symbol, or both at once.
    fn device(&mut self, doc: &Document) -> Vec<Op> {
        let id = *self.one(&[STRIP, STRIP, RELAY, CONNECTORS[0]]);
        let before = doc.devices()[&id].clone();
        let mut ops = Vec::new();
        let to = if self.rng.chance(20) { None } else { Some(self.one(&SYMBOLS).0) };
        if let Some(to) = to {
            self.embed(doc, to, &mut ops);
        }
        if id != STRIP && self.rng.chance(50) {
            if to != before.definition {
                ops.push(Op::SetDeviceDefinition { id, before: before.definition, after: to });
            }
            return ops;
        }
        let mut after = before.clone();
        if let DeviceType::TerminalStrip(s) = &mut after.device_type {
            let n = 1 + self.rng.below(3) as u32;
            if s.jumper_bars.remove(&n).is_none() || self.rng.chance(50) {
                let text = *self.one(&["1-2", "2-3", "1, 3", "1.2-3.2", "2.1-2.3", "1.3, 3.3", "1/2, 2", "3.2, 1.2"]);
                let bar = super::bar(s, text);
                s.jumper_bars.insert(n, bar);
            }
        } else {
            after = after.with_tag(Some(&format!("K{}", self.rng.below(9))), Default::default());
        }
        if self.rng.chance(40) {
            after.definition = to;
        }
        if after != before {
            ops.push(Op::ModifyDevice { id, before, after });
        }
        ops
    }

    /// A symbol's own drawing replaced under the same ID, as a project symbol is.
    fn redefine(&mut self, doc: &Document) -> Vec<Op> {
        let have: Vec<_> = doc.definitions().iter().collect();
        if have.is_empty() {
            return Vec::new();
        }
        let (id, old) = *self.one(&have);
        let new = definition(self.one(&SYMBOLS).1);
        vec![Op::RemoveDefinition { id: *id, definition: old.clone() }, Op::EmbedDefinition { id: *id, definition: new }]
    }

    fn arrow(&mut self, doc: &Document) -> Vec<Op> {
        let name = *self.one(&[Some("24V"), Some(" 24v"), Some("0V"), Some("L1"), None]);
        let aids: Vec<(&AidId, &Aid)> = doc.aids().iter().collect();
        if aids.is_empty() || self.rng.chance(50) {
            let id: AidId = self.ids.fresh();
            let points = 1 + self.rng.below(2);
            let mut ops = vec![Op::CreateAid { id, aid: continuation(name) }];
            ops.extend((0..points).map(|_| Op::AddConnectionPoint { id: self.ids.fresh(), connection_point: point(id, None, None) }));
            return ops;
        }
        let (id, aid) = *self.one(&aids);
        if self.rng.chance(50) {
            let after = continuation(name);
            return if after == *aid { Vec::new() } else { vec![Op::ModifyAid { id: *id, before: aid.clone(), after }] };
        }
        let mut ops = vec![Op::DeleteAid { id: *id, aid: aid.clone() }];
        for (t, _) in doc.connection_points_of(*id) {
            self.remove_point(doc, t, &mut ops);
        }
        ops
    }

    fn route_end(&mut self, doc: &Document, page: PageId, not: Option<RouteId>) -> RouteEnd {
        let points: Vec<_> = doc.connection_points().keys().copied().collect();
        let routes: Vec<_> = doc.routes_on(page).filter(|r| Some(*r) != not).collect();
        match self.rng.below(10) {
            0 => RouteEnd::Free,
            1..=3 if !routes.is_empty() => RouteEnd::On { route: *self.one(&routes), at: Pt::new(5.0, 0.0) },
            _ if !points.is_empty() => RouteEnd::Point(*self.one(&points)),
            _ => RouteEnd::Free,
        }
    }

    fn line(&mut self, doc: &Document) -> Vec<Op> {
        let page = *self.one(&PAGES);
        let have: Vec<_> = doc.routes().iter().collect();
        if have.is_empty() || self.rng.chance(65) {
            let ends = [self.route_end(doc, page, None), self.route_end(doc, page, None)];
            let route = Route::new(page, vec![Pt::new(0.0, 0.0), Pt::new(9.0, 0.0)], ends);
            return vec![Op::AddRoute { id: self.ids.fresh(), route }];
        }
        let (id, route) = *self.one(&have);
        if self.rng.chance(50) {
            let mut after = route.clone();
            after.ends[self.rng.below(2)] = self.route_end(doc, route.page, Some(*id));
            return if after == *route { Vec::new() } else { vec![Op::ModifyRoute { id: *id, before: route.clone(), after }] };
        }
        let (mut ops, mut gone) = (Vec::new(), vec![*id]);
        while let Some(r) = gone.pop() {
            let op = Op::RemoveRoute { id: r, route: doc.routes()[&r].clone() };
            if !ops.contains(&op) {
                ops.push(op);
                gone.extend(doc.tees_of(r));
            }
        }
        ops
    }

    /// A wire with no route (a file made elsewhere), or a wire's number changed or fixed.
    fn wire(&mut self, doc: &Document) -> Vec<Op> {
        let have: Vec<_> = doc.wires().iter().collect();
        let points: Vec<_> = doc.connection_points().keys().copied().collect();
        if have.is_empty() || self.rng.chance(40) {
            if points.len() < 2 {
                return Vec::new();
            }
            let (a, b) = (*self.one(&points), *self.one(&points));
            return if a == b {
                Vec::new()
            } else {
                vec![Op::CreateWire { id: self.ids.fresh(), wire: Wire::new(self.ids.fresh(), self.ids.fresh(), a, b) }]
            };
        }
        let (id, before) = *self.one(&have);
        if self.rng.chance(30) {
            return vec![Op::DeleteWire { id: *id, wire: before.clone() }];
        }
        let kind = if self.rng.chance(30) { NumberKind::Fixed } else { NumberKind::Auto };
        let number = WireNumber { text: format!("24V-{}", self.rng.below(4)).parse().unwrap(), kind };
        let after = Wire { number: Some(number), ..before.clone() };
        if after == *before { Vec::new() } else { vec![Op::ModifyWire { id: *id, before: before.clone(), after }] }
    }

    /// One to three edits as one transaction, its ops in a random order.
    fn edit(&mut self, doc: &Document) -> Vec<Op> {
        let mut ops: Vec<Op> = Vec::new();
        for _ in 0..1 + self.rng.below(3) {
            let more = match self.rng.below(16) {
                0..=4 => self.symbol(doc),
                5 | 6 => self.erase(doc),
                7 | 8 => self.redraw(doc),
                9 | 10 => self.device(doc),
                11 => self.redefine(doc),
                12 => self.arrow(doc),
                13 | 14 => self.line(doc),
                _ => self.wire(doc),
            };
            ops.extend(more.into_iter().filter(|o| !ops.contains(o)).collect::<Vec<_>>());
        }
        if self.rng.chance(60) {
            self.shuffle(&mut ops);
        }
        ops
    }
}

fn placed(page: PageId, definition: DefinitionId) -> Item {
    let style = Style { layer: LAYER, color: Color::ByLayer, linetype: "ByLayer".parse().unwrap(), lineweight: -1 };
    Item::new(page, style, ItemKind::Symbol(SymbolInstance { definition, placement: Placement::default() }))
}

/// The project every run starts from.
fn start(seed: u64) -> Ledger {
    let mut l = Ledger::new(seed);
    let strip = Device { device_type: DeviceType::TerminalStrip(Default::default()), ..Device::default() };
    let sub = Device { part_of: Some(Box::new(PartOf { device: RELAY, name: "X1".parse().unwrap() })), ..Device::default() };
    let mut ops: Vec<Op> = PAGES.iter().enumerate().map(|(i, p)| Op::AddPage { id: *p, page: Page::titled("p").unwrap(), index: i }).collect();
    ops.push(Op::AddLayer { id: LAYER, layer: Layer { name: "0".parse().unwrap() } });
    for (id, device) in [(CONNECTORS[0], Device::default()), (CONNECTORS[1], sub), (STRIP, strip), (RELAY, Device::default())] {
        ops.push(Op::CreateDevice { id, device });
    }
    l.commit(Author::User, "start", ops).unwrap();
    l
}

fn names(ops: &[Op]) -> String {
    ops.iter().map(Op::name).collect::<Vec<_>>().join(", ")
}

/// `ops` one at a time on a copy of `doc`, whatever state each leaves; an op that does not apply changes no net either.
fn one_at_a_time(doc: &Document, ops: &[Op]) -> Result<(), String> {
    let mut d = doc.clone();
    for op in ops {
        let r = op.apply(&mut d);
        right(&d).map_err(|e| format!("{} ({}): {e}", op.name(), if r.is_ok() { "applied" } else { "refused" }))?;
    }
    Ok(())
}

/// Whether a commit was kept. One refused because its nets were wrong is a fault, not a refusal.
fn kept<T>(r: &ecad_model::Result<T>, what: &str) -> Result<bool, String> {
    match r {
        Ok(_) => Ok(true),
        Err(e) if e.to_string().contains("the kept nets") => Err(format!("{what}: {e}")),
        Err(_) => Ok(false),
    }
}

/// One commit of `ops`, kept or refused.
fn commit(l: &mut Ledger, ops: Vec<Op>, tally: &mut Tally) -> Result<bool, String> {
    if ops.is_empty() {
        return Ok(false);
    }
    one_at_a_time(l.document(), &ops)?;
    let said = names(&ops);
    let named: Vec<&'static str> = ops.iter().map(Op::name).collect();
    let kept = kept(&l.commit(Author::User, "edit", ops), &format!("commit of {said}"))?;
    right(l.document()).map_err(|e| format!("commit of {said} (kept: {kept}): {e}"))?;
    if kept {
        tally.kept += 1;
        tally.ops.extend(named);
    } else {
        tally.refused += 1;
    }
    Ok(kept)
}

fn edits(l: &mut Ledger, g: &mut Drawer, n: usize, tally: &mut Tally) -> Result<Vec<Op>, String> {
    let from = l.log().len();
    for _ in 0..n {
        if g.rng.chance(15) && l.undo_label() != Some("start") {
            let r = if g.rng.chance(60) { l.undo(Author::User) } else { l.redo(Author::User) };
            right(l.document()).map_err(|e| format!("undo or redo: {e}"))?;
            tally.undone += usize::from(kept(&r, "undo or redo")?);
            continue;
        }
        // A Restore: the difference to an earlier state, in the order it is written.
        if g.rng.chance(12) {
            let seq = 1 + g.rng.below(l.head() as usize) as u64;
            let then = l.state_at(seq).map_err(|e| e.to_string())?;
            let ops = ecad_model::document::diff::ops_between(l.document(), &then, &|_| true);
            if commit(l, ops, tally)? {
                tally.restored += 1;
                // Wires follow their routes in the same step, so what is restored is compared without them.
                let drawn = |d: &Document| (d.connection_points().clone(), d.routes().clone(), d.representations().clone(), d.definitions().clone());
                if drawn(l.document()) != drawn(&then) {
                    return Err(format!("step {seq} was not restored"));
                }
            }
            continue;
        }
        let mut ops = g.edit(l.document());
        // Now and then one that no longer applies, last: the whole edit is taken back.
        if g.rng.chance(8)
            && let Some((id, r)) = l.document().routes().iter().next()
        {
            let route = Route { points: vec![Pt::new(1.0, 1.0), Pt::new(2.0, 2.0)], ..r.clone() };
            ops.push(Op::RemoveRoute { id: *id, route });
        }
        commit(l, ops, tally)?;
    }
    Ok(l.log().get(from..).unwrap_or(&[]).iter().flat_map(|t| t.ops.iter().cloned()).collect())
}

/// Whether two nets of `before` are one in `after`.
fn joined(before: &Document, after: &Document) -> bool {
    let mut was = BTreeMap::new();
    before.connection_points().keys().any(|t| {
        let old = before.connectivity().net_of_connection_point(*t);
        let new = after.connectivity().net_of_connection_point(*t);
        new.is_some_and(|n| was.insert(n, old).is_some_and(|x| x != old))
    })
}

/// `source` merged into `target`, both from `ancestor`; each conflict takes a random answer.
fn merge(target: &mut Ledger, source: &Ledger, ancestor: &Document, scope: &Scope, g: &mut Drawer, tally: &mut Tally) -> Result<(), String> {
    let all = |_: &str| true;
    let high = HighWater::new();
    let rule = |_: Obj, _: &str, v: &str| -> Result<String, RuleError> { Ok(v.to_string()) };
    let join = |_: &Document, _: DeviceId, _: DeviceId| -> Result<Vec<Op>, RuleError> { Ok(Vec::new()) };
    let mut choices: BTreeMap<String, Choice> = BTreeMap::new();
    for _ in 0..6 {
        let inp = Inputs {
            ancestor,
            target: target.document(),
            source: source.document(),
            scope,
            target_name: "main",
            source_name: "branch",
            keep_project_key: &all,
            high: &high,
            edit_rule: &rule,
            join: &join,
        };
        let p = plan(&inp, &choices);
        if p.unanswered.is_empty() {
            if p.problem.is_some() {
                return Ok(());
            }
            one_at_a_time(target.document(), &p.ops).map_err(|e| format!("merge of {}: {e}", names(&p.ops)))?;
            let (source_head, ancestor) = (StepPoint { seq: 1, chain: [0; 32] }, BranchPoint { branch: [0; 16], seq: 1, chain: [0; 32] });
            let kind = TxKind::Merge { source: [1; 16], source_head, ancestor };
            let before = target.document().clone();
            let merged = target.commit_merge(Author::User, "Merge", kind, p.ops.clone(), None, ecad_model::Passes::default());
            let kept = kept(&merged, &format!("merge of {}", names(&p.ops)))?;
            // The ledger puts wrong nets right after a merge: that it had to is a fault too.
            if target.nets_renewed() > 0 {
                return Err(format!("merge of {}: {:?}", names(&p.ops), target.diagnostics()));
            }
            right(target.document()).map_err(|e| format!("merge of {} (kept: {kept}): {e}", names(&p.ops)))?;
            tally.merged += usize::from(kept);
            tally.merged_joining += usize::from(joined(&before, target.document()));
            return Ok(());
        }
        for c in p.conflicts.iter().filter(|c| c.chosen.is_none()) {
            let offered: Vec<_> = c.choices.iter().filter(|x| !matches!(x, Choice::Value(_))).cloned().collect();
            if offered.is_empty() {
                return Ok(());
            }
            choices.insert(c.id.clone(), g.one(&offered).clone());
        }
    }
    Ok(())
}

/// A project drawn, forked into two branches each edited, merged, and edited again.
fn run(seed: u64, steps: usize, tally: &mut Tally) -> Result<(), String> {
    let mut g = Drawer::new(seed);
    let mut main = start(seed);
    let first = g.rng.below(steps + 1);
    edits(&mut main, &mut g, first, tally)?;
    for _ in 0..2 {
        let ancestor = main.document().clone();
        let mut branch = main.clone();
        let mut scope = Scope::default();
        let (a, b) = (1 + g.rng.below(steps), 1 + g.rng.below(steps));
        scope.add_ops(&edits(&mut branch, &mut g, a, tally)?);
        scope.add_ops(&edits(&mut main, &mut g, b, tally)?);
        merge(&mut main, &branch, &ancestor, &scope, &mut g, tally)?;
        edits(&mut main, &mut g, 2, tally)?;
    }
    Ok(())
}

/// Every seed of `seeds`; the faults found, with their seeds.
fn runs(seeds: impl IntoIterator<Item = u64>, steps: usize) -> (Tally, Vec<String>) {
    let (mut tally, mut faults) = (Tally::default(), Vec::new());
    for (done, seed) in seeds.into_iter().enumerate() {
        // A long run may be stopped before its end: how far it got, and each fault at once.
        if done > 0 && done % 100 == 0 {
            println!("{done} runs, {} faults, {} commits kept, {} merges", faults.len(), tally.kept, tally.merged);
        }
        // The commit's own check panics in a debug build: its words are the fault.
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run(seed, steps, &mut tally)));
        let fault = match r {
            Ok(Ok(())) => continue,
            Ok(Err(e)) => format!("seed {seed}: {e}"),
            Err(p) => format!("seed {seed}: panic: {}", p.downcast_ref::<String>().cloned().unwrap_or_default()),
        };
        println!("{fault}");
        faults.push(fault);
    }
    (tally, faults)
}

/// A branch draws a pin and its mate, main draws the same pin: merged, the mate joins both drawings of it. The merge
/// brings the mate's symbol after the mate itself, and nothing in it names main's drawing.
#[test]
fn a_pin_two_branches_drew_is_joined_to_its_mate_by_the_merge() {
    let mut g = Drawer::new(1);
    let mut main = start(1);
    let mut branch = main.clone();
    let (socket, plug, x) = (SYMBOLS[1].0, SYMBOLS[2].0, CONNECTORS[0]);
    let mut scope = Scope::default();
    for (on_branch, symbol, key, page) in [(true, socket, ".s", 0), (true, plug, ".p", 0), (false, socket, ".s", 1)] {
        let l = if on_branch { &mut branch } else { &mut main };
        let ops = g.draw(l.document(), x, symbol, &[key], "1", PAGES[page]);
        scope.add_ops(&ops);
        l.commit(Author::User, "draw", ops).unwrap();
    }
    let ancestor = start(1).document().clone();
    let mut tally = Tally::default();
    merge(&mut main, &branch, &ancestor, &scope, &mut g, &mut tally).unwrap();
    assert_eq!(tally.merged, 1);
    let d = main.document();
    let nets: BTreeSet<_> = d.connection_points_of(x).map(|(t, _)| d.connectivity().net_of_connection_point(t)).collect();
    assert_eq!((d.connection_points_of(x).count(), nets.len()), (3, 1), "two drawings of the pin and its mate, one net");
}

/// A line's end at a point that is gone is free, for the walk of the wires as for the net: seed 1000 draws one.
#[test]
fn a_line_whose_point_is_gone_does_not_count_it() {
    let (_, faults) = runs(1_000..1_001, 14);
    assert!(faults.is_empty(), "{faults:?}");
}

#[test]
fn the_kept_nets_equal_a_fresh_build_through_edits_undo_and_merges() {
    let (t, faults) = runs(1..=40, 8);
    assert!(faults.is_empty(), "{} faults:\n{}", faults.len(), faults.iter().take(10).cloned().collect::<Vec<_>>().join("\n"));
    // The runs reach what they are about.
    assert!(t.kept > t.refused && t.undone > 20 && t.restored > 20 && t.merged > 30 && t.merged_joining > 5, "{t:?}");
    for op in ["EmbedDefinition", "RemoveDefinition", "ModifyRepresentation", "ModifyItem", "ModifyDevice", "SetDeviceDefinition", "ModifyAid"] {
        assert!(t.ops.contains(op), "no kept {op}: {t:?}");
    }
}

/// `KEPT_NETS_SEEDS=from..to` chooses the seeds.
#[test]
#[ignore = "slow: many seeds, for a change to the nets"]
fn the_kept_nets_equal_a_fresh_build_at_length() {
    let given = std::env::var("KEPT_NETS_SEEDS").ok().and_then(|s| s.split_once("..").and_then(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?))));
    let (from, to): (u64, u64) = given.unwrap_or((1_000, 6_000));
    let (t, faults) = runs(from..to, 14);
    println!("{} runs, {} faults, {t:?}", to - from, faults.len());
    assert!(faults.is_empty(), "{} faults:\n{}", faults.len(), faults.iter().take(20).cloned().collect::<Vec<_>>().join("\n"));
}
