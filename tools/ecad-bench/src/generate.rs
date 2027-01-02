//! Deterministic synthetic projects.
//!
//! # Semantics
//! - Every page holds the same pattern: `components / pages` coil symbols in a row, each with
//!   terminals A1 (top) and A2 (bottom); `wires / pages` wires, wire `j` drawn as one route from A2
//!   of component `j mod n` to A1 of component `(j + 1) mod n` and recorded with its wire, so
//!   parallel wires share a pair of terminals and each pair is one net; `cables / pages` cables, cable `c`
//!   taking every wire of pair `c` with core labels `1, 2, …` and a slash across them.
//! - The first cable of each page except the last is continued on the next page as
//!   `addreference` records it: a reference end on each page (a
//!   [`ecad_model::Form::CableEnd`] of the cable with one Point item), one stub per
//!   member on the next page (a route with free ends: cross-page wires form there) and a
//!   slash there.
//! - Only existing ops are used, shaped as the commands record them (`place`, `wire`,
//!   `cableslash`, `newpage`, `addreference`, `move`, `undo`, `redo`; a page rename is
//!   recorded as a page removed and added again, the only way an existing op can rename one).
//! - **Lean**: one transaction per object. **Churned**: the same final document, each object step
//!   followed by an undo, a redo and an edit made and reverted (a move or a rename), so the log
//!   is about five times longer.
//! - IDs come from fixed seeds, no clock is read and the file header records no creation time,
//!   so the same tier gives byte-identical files.
//!
//! The ops are applied once, in order, without the per-transaction invariant check (generation
//! is not what is measured); opening the file replays and checks every transaction.
//!
//! This module does not use the canvas.

use ecad_model::objects::aid::ReferenceDirection;
use std::collections::{BTreeMap, BTreeSet};

use ecad_model::{
    Author, Cable, CableId, Color, ConductorId, ConnectionPoint, ConnectionPointDef, ConnectionPointId, Core, Definition, DefinitionId, Device,
    DeviceId, Document, Form, IdAllocator, Item, ItemId, ItemKind, Layer, LayerId, Ledger, LengthUnit, NetId, Op, Page, PageId, Placement, Primitive,
    ProjectId, ProjectSettings, Pt, Representation, RepresentationId, Route, RouteEnd, RouteId, Style, Subject, SymbolInstance, Transaction, TxId,
    TxKind, Wire, WireId,
};

/// The role the model gives a cable reference end: its own constant, so the generated references
/// are the ones `ecad_model::connectivity::derive::cable_references` derives.
/// Seed of every ID the generator allocates.
pub const SEED: u64 = 0x0ECA_D012;
/// What the file header names as its writer.
pub const WRITER: &str = "ecad-bench (synthetic project)";

/// Horizontal distance between components on a page.
const PITCH: f64 = 40.0;
/// The row the components sit on.
const ROW_Y: f64 = 100.0;
/// Distance between parallel wires of one pair.
const LANE: f64 = 2.0;
/// Most generated objects of one kind, so a hand-made tier cannot ask for unbounded memory.
const MAX_OBJECTS: usize = 1_000_000;

/// A project size.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tier {
    pub name: &'static str,
    pub pages: usize,
    pub devices: usize,
    pub wires: usize,
    pub cables: usize,
}

/// The three measured tiers.
pub const TIERS: [Tier; 3] = [
    Tier { name: "small", pages: 10, devices: 100, wires: 500, cables: 50 },
    Tier { name: "medium", pages: 100, devices: 1_000, wires: 5_000, cables: 500 },
    Tier { name: "large", pages: 500, devices: 5_000, wires: 25_000, cables: 2_500 },
];

/// The 25-page project Print Book and release are measured on (printing is
/// timed on a book of a real panel's size, never on the 100- or 500-page tiers). The small tier's
/// density, so per page it is the same drawing.
pub const PRINT_TIER: Tier = Tier { name: "print", pages: 25, devices: 250, wires: 1_250, cables: 125 };

/// The tier called `name`.
pub fn tier(name: &str) -> Option<Tier> {
    TIERS.iter().copied().find(|t| t.name == name)
}

/// How much editing history a project carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Variant {
    Lean,
    Churned,
    /// The lean project plus connectors, PLC nodes, terminal strips, a cover page, ratings and
    /// contacts ([`crate::rich`]). Not part of [`Variant::BOTH`]: the tiers' tables stay as they were.
    Rich,
    /// The lean project plus supplies that feed breakers and loads ([`crate::supplied`]). Not part of [`Variant::BOTH`].
    Supplied,
    /// The lean project plus circuits that work, to be tried ([`crate::tried`]). Not part of [`Variant::BOTH`].
    Tried,
}

impl Variant {
    pub const BOTH: [Variant; 2] = [Variant::Lean, Variant::Churned];

    pub fn name(self) -> &'static str {
        match self {
            Variant::Lean => "lean",
            Variant::Churned => "churned",
            Variant::Rich => "rich",
            Variant::Supplied => "supplied",
            Variant::Tried => "tried",
        }
    }
}

/// A net as the generator intends it: terminals and conductors, each sorted (as
/// `ecad_model::connectivity::derive::nets` reports them).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IntendedNet {
    pub connection_points: Vec<ConnectionPointId>,
    pub wires: Vec<WireId>,
}

/// A cable continued from one page on the next.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Continuation {
    pub cable: CableId,
    pub from: PageId,
    pub to: PageId,
    /// The reference end on `from` and on `to`.
    pub references: [RepresentationId; 2],
}

/// What the generator built and meant.
#[derive(Debug, Clone)]
pub struct Generated {
    pub tier: Tier,
    pub variant: Variant,
    pub project: ProjectId,
    pub ledger: Ledger,
    /// Pages in order.
    pub pages: Vec<PageId>,
    /// Nets in the order `ecad_model::connectivity::derive::nets` reports them.
    pub nets: Vec<IntendedNet>,
    pub continuations: Vec<Continuation>,
}

impl Generated {
    /// The project file's bytes: the whole history written in memory as the app's first save
    /// writes it (the default snapshot interval).
    ///
    /// # Errors
    /// Encoding failed.
    pub fn file_bytes(&self) -> Result<Vec<u8>, String> {
        use ecad_file::{Project, Store, schema::DEFAULT_SNAPSHOT_EVERY};
        let backend = ecad_store::MemoryBackend::new();
        Store::with_backend(backend.clone())
            .map_err(|e| e.to_string())
            .and_then(|store| Project::create(store, self.project, &self.ledger, None, WRITER, DEFAULT_SNAPSHOT_EVERY).map_err(|e| e.to_string()))
            .map_err(|e| format!("writing the {} {} project: {e}", self.tier.name, self.variant.name()))?;
        Ok(backend.bytes())
    }
}

/// A two-terminal coil, 10 × 20, terminals A1 (top) and A2 (bottom): the same shape as the
/// desktop app's built-in experiment definition.
fn coil() -> Definition {
    let r = [(-5.0, -10.0), (5.0, -10.0), (5.0, 10.0), (-5.0, 10.0)];
    Definition {
        graphics: vec![
            Primitive::Polyline { vertices: r.iter().map(|(x, y)| Pt::new(*x, *y)).collect(), closed: true, bulges: ecad_model::Bulges::STRAIGHT }
                .into(),
        ],
        connection_points: vec![
            ConnectionPointDef {
                key: ecad_model::PointKey::def("A1"),
                label: Some(ecad_model::text!(ecad_model::PointLabel, "A1")),
                at: Pt::new(0.0, 10.0),
                accepts: Default::default(),
                polarity: None,
                role: None,
                earth: None,
            },
            ConnectionPointDef {
                key: ecad_model::PointKey::def("A2"),
                label: Some(ecad_model::text!(ecad_model::PointLabel, "A2")),
                at: Pt::new(0.0, -10.0),
                accepts: Default::default(),
                polarity: None,
                role: None,
                earth: None,
            },
        ],
        ..Definition::new(ecad_model::text!(ecad_model::DefinitionName, "Coil (bench)"))
    }
}

/// The log being built and the document it leads to.
struct Builder {
    doc: Document,
    log: Vec<Transaction>,
    tx_ids: IdAllocator,
    churned: bool,
}

impl Builder {
    fn push(&mut self, label: &str, kind: TxKind, ops: Vec<Op>) -> Result<TxId, String> {
        for op in &ops {
            op.apply(&mut self.doc).map_err(|e| format!("generator step {label:?}: {e}"))?;
        }
        let id: TxId = self.tx_ids.fresh();
        let seq = self.log.len() as u64 + 1;
        let label = ecad_model::TxLabel::new(label).map_err(|e| format!("generator step {label:?}: {e}"))?;
        self.log.push(Transaction { id, seq, author: Author::User, label, kind, time_ms: None, ops });
        Ok(id)
    }

    /// One object step. Churned: then undo it, redo it, and make and revert `churn` (labelled
    /// `churn_label`), all as separate transactions.
    fn step(&mut self, label: &str, ops: Vec<Op>, churn_label: &str, churn: Vec<Op>) -> Result<(), String> {
        let inverse: Vec<Op> = ops.iter().rev().map(Op::inverse).collect();
        let edit = self.push(label, TxKind::Edit, ops.clone())?;
        if !self.churned {
            return Ok(());
        }
        let undo = self.push(label, TxKind::Undo { of: edit }, inverse)?;
        self.push(label, TxKind::Redo { of: undo }, ops)?;
        if !churn.is_empty() {
            let revert: Vec<Op> = churn.iter().rev().map(Op::inverse).collect();
            self.push(churn_label, TxKind::Edit, churn)?;
            self.push(churn_label, TxKind::Edit, revert)?;
        }
        Ok(())
    }
}

/// An edit that moves item `id` by `dx` (a symbol's origin, or every point of a primitive).
fn moved(id: ItemId, before: Item, dx: f64) -> Op {
    let mut after = before.clone();
    let shift = |p: &mut Pt| p.x += dx;
    match &mut after.kind {
        ItemKind::Symbol(s) => shift(&mut s.placement.origin),
        ItemKind::Primitive(Primitive::Point { at }) => shift(at),
        ItemKind::Primitive(Primitive::Line { a, b }) => {
            shift(a);
            shift(b);
        }
        ItemKind::Primitive(Primitive::Polyline { vertices, .. }) => vertices.iter_mut().for_each(shift),
        ItemKind::Primitive(_) => {}
    }
    Op::ModifyItem { id, before, after }
}

/// Wire `w` of net `net`, `order`th in it, between `ends`, named `name` (its wire number, not
/// fixed, so renumbering reaches it), as [`wire_ops`] makes it.
fn named_wire(net: NetId, conductor: ConductorId, order: u16, ends: [ConnectionPointId; 2], name: &str) -> Wire {
    let number = ecad_model::naming::text::Text::new(name)
        .ok()
        .map(|text| ecad_model::objects::wire::WireNumber { text, kind: ecad_model::objects::wire::NumberKind::Auto });
    let [a, b] = ends;
    Wire { number, net_order: order, ..Wire::new(net, conductor, a, b) }
}

/// The op renaming wire `w` (value `wire`, named `name`) to `<name>X` (the rename step of a wire).
fn renamed_wire(w: WireId, wire: &Wire, name: &str) -> Op {
    let number = ecad_model::naming::text::Text::new(&format!("{name}X"))
        .ok()
        .map(|text| ecad_model::objects::wire::WireNumber { text, kind: ecad_model::objects::wire::NumberKind::Auto });
    Op::ModifyWire { id: w, before: wire.clone(), after: Wire { number, ..wire.clone() } }
}

/// The op renaming cable `k` (value `cable`, tagged `tag`): a cable is written whole.
fn renamed_cable(k: CableId, cable: &Cable, tag: &str) -> Op {
    let mut after = cable.clone();
    after.tag = ecad_model::naming::tag::TagSlot::of_text(Some(&format!("{tag}X")), Default::default());
    Op::ModifyCable { id: k, before: cable.clone(), after }
}

fn slash(cable: CableId, page: PageId, item: ItemId, cores: BTreeSet<ecad_model::CoreId>) -> Representation {
    Representation { form: Form::Slash { cores }, ..drawn(Subject::Cable(cable), page, ecad_model::Role::Slash, vec![item]) }
}

fn drawn(subject: Subject, page: PageId, role: ecad_model::Role, items: Vec<ItemId>) -> Representation {
    Representation {
        texts: Default::default(),
        description: None,
        subject,
        page,
        form: Form::Drawn,
        role,
        items,
        connection_points: BTreeMap::new(),
        locked: false,
        draws: Default::default(),
    }
}

/// A reference end of `cable` on `page`, its Point item `item`, as `addreference` records it.
fn cable_end(cable: CableId, page: PageId, item: ItemId, direction: ReferenceDirection, link: Option<RepresentationId>) -> Representation {
    Representation { form: Form::CableEnd { direction, link }, ..drawn(Subject::Cable(cable), page, ecad_model::Role::Reference, vec![item]) }
}

/// The ops of one route as `wire` records it: a route on `page` through
/// `vertices` with its two ends, its polyline item and its drawn representation. Returns the new
/// route.
pub fn route_ops(ids: &mut IdAllocator, page: PageId, style: &Style, vertices: Vec<Pt>, ends: [RouteEnd; 2]) -> (RouteId, Vec<Op>) {
    let (r, item, rep): (RouteId, ItemId, RepresentationId) = (ids.fresh(), ids.fresh(), ids.fresh());
    let ops = vec![
        Op::AddRoute { id: r, route: Route::new(page, vertices.clone(), ends) },
        Op::AddItem {
            id: item,
            item: Item::new(
                page,
                style.clone(),
                ItemKind::Primitive(Primitive::Polyline { vertices, closed: false, bulges: ecad_model::Bulges::STRAIGHT }),
            ),
        },
        Op::LinkRepresentation { id: rep, rep: drawn(Subject::Route(r), page, ecad_model::Role::Route, vec![item]) },
    ];
    (r, ops)
}

/// The ops of one generated wire: its route ([`route_ops`]) and the wire of net `net`, `order`th
/// in it, numbered `tag`, between `ends` (A, then B). The generator applies its ops without the
/// ledger's rewrite pass, so it records the wire itself, as the rewrite would have; parallel
/// wires of one pair are kept as the bench's tiers count them. Returns the new wire and its value.
pub fn wire_ops(
    ids: &mut IdAllocator, page: PageId, style: &Style, vertices: Vec<Pt>, ends: [ConnectionPointId; 2], net: NetId, order: u16, tag: &str,
) -> (WireId, Wire, Vec<Op>) {
    let (_, mut ops) = route_ops(ids, page, style, vertices, ends.map(RouteEnd::Point));
    let (w, conductor): (WireId, ConductorId) = (ids.fresh(), ids.fresh());
    let wire = named_wire(net, conductor, order, ends, tag);
    ops.push(Op::CreateWire { id: w, wire: wire.clone() });
    (w, wire, ops)
}

/// The add-wire transaction the edit timing commits on an opened project: a route on the first
/// page between the first two distinct terminals shown there, on layer `0`; the commit's rewrite
/// pass makes the wire. `ids` must be a
/// stream the project has not used.
///
/// # Errors
/// The project has no page, no layer `0`, or fewer than two terminals on its first page.
pub fn added_wire(doc: &Document, ids: &mut IdAllocator) -> Result<Vec<Op>, String> {
    let page = *doc.page_order().first().ok_or("the project has no page")?;
    let layer = doc.layers().iter().find(|(_, l)| l.name == "0").map(|(id, _)| *id).ok_or("the project has no layer 0")?;
    let shown = ecad_model::connectivity::derive::connection_point_positions(doc, page);
    let (t1, _, p1) = *shown.first().ok_or("no terminal on the first page")?;
    let (t2, _, p2) = *shown.iter().find(|(t, _, _)| *t != t1).ok_or("fewer than two terminals on the first page")?;
    let style = Style { layer, color: Color::ByLayer, linetype: ecad_model::text!(ecad_model::LinetypeName, "ByLayer"), lineweight: -1 };
    let bend = Pt::new(p1.x, p2.y);
    Ok(route_ops(ids, page, &style, vec![p1, bend, p2], [RouteEnd::Point(t1), RouteEnd::Point(t2)]).1)
}

/// Generate `tier` with the history of `variant`.
///
/// # Errors
/// A tier whose shape the pattern cannot hold (no pages, more cables than components per page,
/// counts that do not divide by the pages, or more than a million objects of a kind), or an
/// internal inconsistency (reported, never a panic).
pub fn generate(tier: Tier, variant: Variant) -> Result<Generated, String> {
    if variant == Variant::Rich {
        return crate::rich::generate_rich(tier).map_err(|e| e.to_string());
    }
    if variant == Variant::Supplied {
        return crate::supplied::generate_supplied(tier);
    }
    if variant == Variant::Tried {
        return crate::tried::generate_tried(tier);
    }
    let p_count = tier.pages;
    let shape_err = || {
        format!(
            "tier {}: pages must be at least 1, every count must divide by the pages, cables per page may not \
             exceed devices per page, and no count may exceed {MAX_OBJECTS}",
            tier.name
        )
    };
    let counts = [tier.pages, tier.devices, tier.wires, tier.cables];
    if p_count == 0
        || counts.iter().any(|c| *c > MAX_OBJECTS || c % p_count != 0)
        || tier.cables / p_count > tier.devices / p_count
        || (tier.wires > 0 && tier.devices == 0)
    {
        return Err(shape_err());
    }
    let (n, m, k) = (tier.devices / p_count, tier.wires / p_count, tier.cables / p_count);

    let mut ids = IdAllocator::seeded(SEED);
    let mut b = Builder {
        doc: Document::default(),
        log: Vec::new(),
        tx_ids: IdAllocator::seeded(SEED.rotate_left(32)),
        churned: variant == Variant::Churned,
    };
    let project: ProjectId = ids.fresh();
    let (first_page, layer): (PageId, LayerId) = (ids.fresh(), ids.fresh());
    // As `Project::create` records a new project.
    b.push(
        "New project",
        TxKind::Edit,
        vec![
            Op::AddPage { id: first_page, page: Page::titled("1").map_err(|e| e.to_string())?, index: 0 },
            Op::AddLayer { id: layer, layer: Layer { name: ecad_model::text!(ecad_model::LayerName, "0") } },
            Op::SetProjectSettings {
                before: ProjectSettings::default(),
                after: ProjectSettings { length_unit: LengthUnit::Millimetre, ..ProjectSettings::default() },
            },
        ],
    )?;
    let style = Style { layer, color: Color::ByLayer, linetype: ecad_model::text!(ecad_model::LinetypeName, "ByLayer"), lineweight: -1 };
    let definition: DefinitionId = ids.fresh();
    let def = coil();

    let mut pages = Vec::with_capacity(p_count);
    let mut nets = Vec::new();
    let mut continuations = Vec::new();
    // The first cable of the previous page and its members, to continue on this page.
    let mut previous: Option<(PageId, CableId, Vec<WireId>, Pt)> = None;
    let (mut comp_no, mut wire_no, mut cable_no) = (0usize, 0usize, 0usize);

    for p in 0..p_count {
        let page = if p == 0 {
            first_page
        } else {
            let id: PageId = ids.fresh();
            let title = (p + 1).to_string();
            let renamed_page = Page::titled(format!("{title} (draft)")).map_err(|e| e.to_string())?;
            b.step(
                "New page",
                vec![Op::AddPage { id, page: Page::titled(&title).map_err(|e| e.to_string())?, index: p }],
                "Rename page",
                vec![Op::ModifyPage { id, before: Page::titled(&title).map_err(|e| e.to_string())?, after: renamed_page }],
            )?;
            id
        };
        pages.push(page);

        // Components (`place`): terminals A1 and A2 of each, in placement order.
        let mut connection_points: Vec<(ConnectionPointId, ConnectionPointId, Pt)> = Vec::with_capacity(n);
        let mut comp_ids: Vec<DeviceId> = Vec::with_capacity(n);
        for i in 0..n {
            comp_no += 1;
            let (c, item, rep): (DeviceId, ItemId, RepresentationId) = (ids.fresh(), ids.fresh(), ids.fresh());
            let mut ops = Vec::new();
            if comp_no == 1 {
                ops.push(Op::EmbedDefinition { id: definition, definition: def.clone() });
            }
            let component = Device { definition: Some(definition), ..Device::default() }
                .with_tag(Some(&format!("-K{comp_no}")), ecad_model::naming::tag::TagState::Automatic);
            ops.push(Op::CreateDevice { id: c, device: component });
            let mut keyed = Vec::new();
            for td in &def.connection_points {
                let t: ConnectionPointId = ids.fresh();
                ops.push(Op::AddConnectionPoint {
                    id: t,
                    connection_point: ConnectionPoint {
                        owner: c.into(),
                        label: td.label.clone(),
                        key: Some(td.key.clone()),
                        accepts: td.accepts,
                        polarity: td.polarity,
                        protective_earth: false,
                        not_used: false,
                        heading: None,
                        seat: None,
                        test_pulse: None,
                        role: None,
                    },
                });
                keyed.push(t);
            }
            let origin = Pt::new(PITCH * i as f64 + PITCH / 2.0, ROW_Y);
            let placement = Placement { origin, ..Placement::default() };
            let symbol = Item::new(page, style.clone(), ItemKind::Symbol(SymbolInstance { definition, placement }));
            ops.push(Op::AddItem { id: item, item: symbol.clone() });
            ops.push(Op::LinkRepresentation {
                id: rep,
                rep: Representation {
                    texts: Default::default(),
                    description: None,
                    subject: Subject::Device(c),
                    page,
                    form: Form::Symbol,
                    role: ecad_model::Role::Part(ecad_model::PartRole::Head),
                    items: vec![item],
                    connection_points: BTreeMap::new(),
                    locked: false,
                    draws: Default::default(),
                },
            });
            b.step("Place symbol", ops, "Move", vec![moved(item, symbol, 10.0)])?;
            let (Some(a1), Some(a2)) = (keyed.first().copied(), keyed.get(1).copied()) else {
                return Err("generator: the coil has two terminals".into());
            };
            connection_points.push((a1, a2, origin));
            comp_ids.push(c);
        }

        // Wires (`wire`), a route between two connection points each; pair `j mod n`.
        let mut pair_wires: Vec<Vec<WireId>> = vec![Vec::new(); n];
        let mut pair_lows: Vec<f64> = vec![0.0; n];
        let mut pair_nets: BTreeMap<usize, NetId> = BTreeMap::new();
        for j in 0..m {
            wire_no += 1;
            let pair = j % n;
            let lane = (j / n) as f64;
            let (Some((_, from_t, from_at)), Some((to_t, _, to_at))) =
                (connection_points.get(pair).copied(), connection_points.get((pair + 1) % n).copied())
            else {
                return Err("generator: a wire's component is missing".into());
            };
            let a = Pt::new(from_at.x, from_at.y - 10.0);
            let z = Pt::new(to_at.x, to_at.y + 10.0);
            let low = ROW_Y - 20.0 - LANE * lane;
            let high = ROW_Y + 20.0 + LANE * lane;
            let mid = a.x + PITCH / 2.0;
            let vertices = vec![a, Pt::new(a.x, low), Pt::new(mid, low), Pt::new(mid, high), Pt::new(z.x, high), z];
            let tag = format!("W{wire_no}");
            let net = *pair_nets.entry(pair).or_insert_with(|| ids.fresh());
            let order = pair_wires.get(pair).map_or(1, |l| l.len() + 1);
            let order = u16::try_from(order).map_err(|_| "generator: more parallel wires than a net's order holds".to_string())?;
            let (w, wire, ops) = wire_ops(&mut ids, page, &style, vertices, [from_t, to_t], net, order, &tag);
            b.step("Wire", ops, "Rename", vec![renamed_wire(w, &wire, &tag)])?;
            if let Some(list) = pair_wires.get_mut(pair) {
                list.push(w);
            }
            if let Some(l) = pair_lows.get_mut(pair) {
                *l = low;
            }
        }
        for (pair, wires) in pair_wires.iter().enumerate() {
            if wires.is_empty() {
                continue;
            }
            let (Some((_, from_t, _)), Some((to_t, _, _))) = (connection_points.get(pair), connection_points.get((pair + 1) % n)) else {
                return Err("generator: a net's component is missing".into());
            };
            let mut ts = vec![*from_t, *to_t];
            ts.sort();
            let mut cs = wires.clone();
            cs.sort();
            nets.push(IntendedNet { connection_points: ts, wires: cs });
        }

        // Cables (`cableslash`): cable `c` takes every wire of pair `c`, cores `1, 2, …`.
        let mut first_cable: Option<(CableId, Vec<WireId>, Pt)> = None;
        for c in 0..k {
            cable_no += 1;
            let members = pair_wires.get(c).cloned().unwrap_or_default();
            let x = connection_points.get(c).map_or(0.0, |t| t.2.x) + PITCH / 4.0;
            let lowest = pair_lows.get(c).copied().unwrap_or(ROW_Y);
            let (from, to) = (Pt::new(x - 2.0, ROW_Y - 17.0), Pt::new(x + 2.0, lowest - 3.0));
            let (cable, item, rep): (CableId, ItemId, RepresentationId) = (ids.fresh(), ids.fresh(), ids.fresh());
            let tag = format!("-W{cable_no}");
            let cores =
                members.iter().enumerate().map(|(index, w)| Core::on_wire(*w, ecad_model::CoreLabel::new(&(index + 1).to_string()).ok())).collect();
            let value = Cable { tag: ecad_model::naming::tag::TagSlot::of_text(Some(&tag), Default::default()), cores, ..Cable::default() };
            let shows = value.cores.iter().map(|c| c.id).collect();
            let rename = renamed_cable(cable, &value, &tag);
            let mut ops = vec![Op::CreateCable { id: cable, cable: value }];
            ops.push(Op::AddItem { id: item, item: Item::new(page, style.clone(), ItemKind::Primitive(Primitive::Line { a: from, b: to })) });
            ops.push(Op::LinkRepresentation { id: rep, rep: slash(cable, page, item, shows) });
            b.step("Cable slash", ops, "Rename", vec![rename])?;
            if c == 0 {
                first_cable = Some((cable, members, Pt::new(x + PITCH / 4.0, lowest - 6.0)));
            }
        }

        // The previous page's first cable continues here (a To reference there, a From one here).
        if let Some((from_page, cable, members, at)) = previous.take() {
            let (item, rep): (ItemId, RepresentationId) = (ids.fresh(), ids.fresh());
            let point = Item::new(from_page, style.clone(), ItemKind::Primitive(Primitive::Point { at }));
            b.step(
                "Cable reference",
                vec![
                    Op::AddItem { id: item, item: point.clone() },
                    Op::LinkRepresentation { id: rep, rep: cable_end(cable, from_page, item, ReferenceDirection::To, None) },
                ],
                "Move",
                vec![moved(item, point, 5.0)],
            )?;
            let here = Pt::new(PITCH / 2.0, ROW_Y + 80.0);
            let (ref_item, ref_rep): (ItemId, RepresentationId) = (ids.fresh(), ids.fresh());
            let ref_point = Item::new(page, style.clone(), ItemKind::Primitive(Primitive::Point { at: here }));
            let mut ops = vec![
                Op::AddItem { id: ref_item, item: ref_point.clone() },
                Op::LinkRepresentation { id: ref_rep, rep: cable_end(cable, page, ref_item, ReferenceDirection::From, Some(rep)) },
            ];
            // One stub per member: a route with free ends (cross-page wires form there).
            for lane in 0..members.len() {
                let y = here.y - 5.0 * lane as f64;
                let (_, stub) =
                    route_ops(&mut ids, page, &style, vec![Pt::new(here.x, y), Pt::new(here.x + 30.0, y)], [RouteEnd::Free, RouteEnd::Free]);
                ops.extend(stub);
            }
            let span = 5.0 * members.len() as f64;
            let (slash_item, slash_rep): (ItemId, RepresentationId) = (ids.fresh(), ids.fresh());
            ops.push(Op::AddItem {
                id: slash_item,
                item: Item::new(
                    page,
                    style.clone(),
                    ItemKind::Primitive(Primitive::Line { a: Pt::new(here.x + 13.0, here.y + 3.0), b: Pt::new(here.x + 17.0, here.y - span) }),
                ),
            });
            ops.push(Op::LinkRepresentation { id: slash_rep, rep: slash(cable, page, slash_item, BTreeSet::new()) });
            b.step("Continue cable", ops, "Move", vec![moved(ref_item, ref_point, 5.0)])?;
            continuations.push(Continuation { cable, from: from_page, to: page, references: [rep, ref_rep] });
        }
        previous = first_cable.map(|(cable, members, at)| (page, cable, members, at));
    }
    b.doc.check().map_err(|e| format!("generated {} {} project is invalid: {e}", tier.name, variant.name()))?;
    nets.sort_by(|a, z| a.wires.cmp(&z.wires));
    let head = b.log.len() as u64;
    let ledger = Ledger::from_checkpoint(b.doc, head, b.log, SEED)
        .map_err(|e| format!("generated {} {} history is invalid: {e}", tier.name, variant.name()))?;
    Ok(Generated { tier, variant, project, ledger, pages, nets, continuations })
}
