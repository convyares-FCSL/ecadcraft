//! `addreference`: one end of a reference, of a cable or of a wire, where it leaves a page (To) or arrives on it (From).
//!
//! # Semantics
//! - The person says To or From, and which end it is linked to; neither is worked out here.
//! - A cable's end stores both ([`Form::CableEnd`]). Asked for the wires too (`toward`), the end is where the cable's next
//!   drawing starts: each loose line goes on through a named point on both ends to a new line here.
//! - A wire's end is an arrow with a name ([`Aid::Continuation`]), and the arrows of one name belong together.

use std::collections::BTreeMap;

use ecad_model::geometry::units::{Degrees, Radians};
use ecad_model::objects::aid::ReferenceDirection;
use ecad_model::{
    AidId, CableId, ConnectionPointId, Document, End, Form, IdAllocator, Item, ItemId, ItemKind, Op, PageId, Placement, Primitive, Pt,
    Representation, RepresentationId, RouteEnd, RouteId, Style, Subject, WireId,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::commands::input::{MAX_COORD, Point};
use crate::commands::run::{Cx, Generic, Outcome, Reply, Request, Slot, State};
use crate::error::CmdError;
use crate::references::cables::{self, Plan};
use crate::wires::kept_number::NumbersBefore;

/// The end a reference is linked to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum ReferenceLink {
    /// The first end waiting on another page, in page order; for the arriving wires, the first a core can go on from.
    Auto(AutoLink),
    /// This one.
    Reference(RepresentationId),
}

/// The word that leaves the choice of the end to the app.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum AutoLink {
    /// `auto`.
    Auto,
}

/// A new reference end: its Point item and its representation.
#[derive(Debug, Clone, PartialEq)]
pub struct Referenced {
    pub item: ItemId,
    pub rep: RepresentationId,
    pub ops: Vec<Op>,
}

/// The reference end's Point at `at` on `page` and its `reference` representation of `cable`.
fn reference_ops(
    ids: &mut IdAllocator, page: PageId, style: Style, cable: CableId, at: Pt, direction: ReferenceDirection, link: Option<RepresentationId>,
) -> Referenced {
    let (item, rep): (ItemId, RepresentationId) = (ids.fresh(), ids.fresh());
    let ops = vec![
        Op::AddItem { id: item, item: Item::new(page, style, ItemKind::Primitive(Primitive::Point { at })) },
        Op::LinkRepresentation {
            id: rep,
            rep: Representation {
                texts: Default::default(),
                description: None,
                subject: Subject::Cable(cable),
                page,
                form: Form::CableEnd { direction, link },
                role: ecad_model::Role::Reference,
                items: vec![item],
                connection_points: BTreeMap::new(),
                locked: false,
            },
        },
    ];
    Referenced { item, rep, ops }
}

/// The ops of a reference end of `cable` on `page` at `at`, with no wires drawn: `direction`, linked to `link`.
///
/// # Errors
/// No such cable; the cable has the most references it can, or leaves a page it has no wire on; no such reference of it.
fn cable_end(
    doc: &Document, ids: &mut IdAllocator, page: PageId, style: Style, cable: CableId, at: Pt, direction: ReferenceDirection,
    link: Option<ReferenceLink>,
) -> Result<Referenced, CmdError> {
    cables::check_reference(doc, page, cable, direction)?;
    let link = match link {
        None => None,
        Some(ReferenceLink::Auto(_)) => Some(cables::waiting(doc, page, cable, direction, None)?),
        Some(ReferenceLink::Reference(r)) => Some(cables::waiting(doc, page, cable, direction, Some(r))?),
    };
    let link = link.and_then(|l| l.into_iter().next()).map(|r| r.reference);
    Ok(reference_ops(ids, page, style, cable, at, direction, link))
}

/// One continued core's stub: a route from the core's named point on the new reference to a free
/// end.
#[derive(Debug, Clone, PartialEq)]
pub struct StubRoute {
    /// The core's index in the cable.
    pub core: usize,
    /// The core's named points: on the source page's reference, and on the new one.
    pub points: [ConnectionPointId; 2],
    pub route: RouteId,
    pub item: ItemId,
    pub free_end: End,
}

/// What drawing the arriving wires adds.
#[derive(Debug, Clone, PartialEq)]
pub struct Continued {
    /// The new reference end.
    pub reference: Referenced,
    pub routes: Vec<StubRoute>,
    pub slash_item: ItemId,
    pub slash_rep: RepresentationId,
    /// What was planned (the skipped members, for the report).
    pub plan: Plan,
    /// Every op, in order: the reference, the stubs, the slash.
    pub ops: Vec<Op>,
}

/// The next drawing of
/// `cable`, on `page`. A reference end at `at`; then, for each continued core (`members`, its wire
/// or its loose line, restricts and orders them), one named point on this reference and on the one it
/// goes on from (`from`, else the one waiting): the source page's loose line lands on the one there, and a stub, a new route from
/// the one here to a free end, is drawn; then a slash across the stubs. Cross-page joins go only
/// through these points: once the stub lands on a device point, the rewrite makes one wire from
/// device point to device point across the pages.
///
/// # Errors
/// `members` longer than a cable holds; the refusals.
#[allow(clippy::too_many_arguments)]
pub(crate) fn continue_cable(
    doc: &Document, ids: &mut IdAllocator, page: PageId, style: Style, cable: CableId, from: Option<RepresentationId>, members: Option<&[WireId]>,
    at: Pt, toward: Pt, tol: f64, look: &dyn ecad_model::look::Look,
) -> Result<Continued, CmdError> {
    if members.is_some_and(|m| m.len() > crate::cables::slash::MAX_CABLE_MEMBERS) {
        return Err(CmdError::refused(cables::too_many_members()));
    }
    let plan = cables::plan_continue(doc, page, cable, from, members, at, toward, tol, look)?;
    let source = doc.representations().get(&plan.source).ok_or(CmdError::refused(cables::no_reference(doc, cable)))?;
    let c = doc.cables().get(&cable).ok_or(CmdError::NotFound(ecad_model::Noun::Cable))?;
    let mut reference = reference_ops(ids, page, style.clone(), cable, at, ReferenceDirection::From, Some(plan.source));
    let mut source_after = source.clone();
    let mut cable_after = c.clone();
    let mut lines = Vec::new();
    let mut routes = Vec::with_capacity(plan.stubs.len());
    let mut stub_ops = Vec::new();
    for stub in &plan.stubs {
        let points: [ConnectionPointId; 2] = [stub.named.unwrap_or_else(|| ids.fresh()), ids.fresh()];
        source_after.connection_points.insert(points[0], stub.line_at);
        if let Some(Op::LinkRepresentation { rep, .. }) = reference.ops.get_mut(1) {
            rep.connection_points.insert(points[1], stub.a);
        }
        if let Some(core) = cable_after.cores.get_mut(stub.core) {
            goes_on(doc, core, plan.source_page, points);
        }
        if let Some(line) = doc.routes().get(&stub.line).filter(|_| stub.named.is_none()) {
            let mut after = line.clone();
            if let Some(e) = after.ends.get_mut(stub.line_end) {
                *e = RouteEnd::Point(points[0]);
            }
            lines.push(Op::ModifyRoute { id: stub.line, before: line.clone(), after });
        }
        let (r, i, add) =
            crate::wires::routes::add_route(ids, page, style.clone(), vec![stub.a, stub.b], [RouteEnd::Point(points[1]), RouteEnd::Free]);
        stub_ops.extend(add);
        routes.push(StubRoute { core: stub.core, points, route: r, item: i, free_end: stub.free_end });
    }
    let mut ops = reference.ops.clone();
    ops.extend(Op::modify_cable(cable, c, cable_after));
    ops.push(Op::ModifyRepresentation { id: plan.source, before: source.clone(), after: source_after });
    ops.extend(lines);
    ops.extend(stub_ops);
    // The slash across the stubs shows the cores they carry.
    let shows = plan.stubs.iter().filter_map(|x| c.cores.get(x.core)).map(|m| m.id).collect();
    let (slash_item, slash_rep, drawn) = crate::cables::commands::draw::draw_slash(ids, page, style, cable, plan.slash.0, plan.slash.1, shows);
    ops.extend(drawn);
    Ok(Continued { reference, routes, slash_item, slash_rep, plan, ops })
}

/// Core `core` goes on from its point `there` on page `from` to its point `here` on the next page. Its named points stay in
/// the order it runs, so the page break is added at the end that is on `from`.
fn goes_on(doc: &Document, core: &mut ecad_model::Core, from: PageId, [there, here]: [ConnectionPointId; 2]) {
    let on_from = |t: Option<&ConnectionPointId>| t.is_some_and(|t| doc.representations_showing(*t).any(|(_, r)| r.page == from));
    let (first, last) = (on_from(core.through.first()), on_from(core.through.last()));
    core.through.retain(|t| *t != there);
    if first && !last {
        core.through.splice(0..0, [here, there]);
    } else {
        core.through.extend([there, here]);
    }
}

/// One continued core's stub.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct StubRow {
    /// The core, counted from 1.
    pub core: usize,
    /// Its named points: on the source page's reference, then on the new one.
    pub points: [ConnectionPointId; 2],
    /// The stub's route.
    pub route: RouteId,
    /// The stub's item.
    pub item: ItemId,
    /// The stub's free end.
    pub free_end: FreeEnd,
}

/// A route's end.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub enum FreeEnd {
    /// Its first point.
    A,
    /// Its last point.
    B,
}

/// A core that does not continue.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct SkippedCore {
    /// The core's conductor.
    pub wire: String,
    /// Why, in words.
    pub reason: String,
}

/// Adds one end of a reference on the active page, in one transaction: of a cable (`cable`) or of a wire (`name`, an arrow
/// that belongs with the others of its name). A cable's end is linked to `link`; with `toward`, a From end also draws the
/// wires that arrive: for each continued core a named point on each end, the source line landed on the one there and a
/// line from the one here to a free end, then a slash across them. Once such a line lands on a device point, one wire runs
/// from device point to device point across the pages.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AddReferenceParams {
    /// The cable, for a cable's reference.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cable: Option<CableId>,
    /// The name it shares with the arrows it belongs with, for a wire's reference (the potential or signal, such as 24V).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// `to`: it leaves the page here. `from`: it arrives here.
    pub direction: ReferenceDirection,
    /// Where it goes: a cable's reference point, or the wire end an arrow stands at.
    pub at: Point,
    /// Of a cable: the end it is linked to, or `auto` for the first one waiting (left out: none yet).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub link: Option<ReferenceLink>,
    /// Of a cable's From end with a `link`: draws the arriving wires, from `at` to here.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub toward: Option<Point>,
    /// With `toward`: the cores that go on, in order, each by its wire or, with no wire yet, its line (default every one
    /// that can).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub members: Option<Vec<WireId>>,
    /// Of a wire: the arrow's caption.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub caption: Option<String>,
    /// Of a wire: the arrow's rotation in degrees (default: along the loose wire that ends at `at`, else down).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rotation: Option<Degrees>,
}

/// `addreference`'s answer: the new end and what it shows.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct AddReferenceReply {
    /// The reference end.
    pub reference: RepresentationId,
    /// Its item.
    pub item: ItemId,
    /// Its page.
    pub page: PageId,
    /// The text it shows.
    pub text: String,
    /// Whether it has no other end yet.
    pub orphan: bool,
    /// Its other end (of several, the first in page order).
    pub partner: Option<RepresentationId>,
    /// A wire's arrow, and the connection point its wire lands on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arrow: Option<AidId>,
    /// The slash across the arriving wires, and its item.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slash: Option<RepresentationId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slash_item: Option<ItemId>,
    /// The arriving wires' lines, one per continued core.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub routes: Vec<StubRow>,
    /// The cores that do not continue, and why.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub skipped: Vec<SkippedCore>,
    /// What to tell the person, a line each.
    pub messages: Vec<String>,
}
impl Reply for AddReferenceReply {}

/// `addreference`: one end of a reference.
pub enum Addreference {}
impl Request for Addreference {
    const ID: &'static str = "addreference";
    type Params = AddReferenceParams;
    type Reply = AddReferenceReply;
}

impl Generic for Addreference {
    const TITLE: &'static str = "Add Reference";
    const STATE: State = State::LastReference;

    fn check(p: &AddReferenceParams, _registry: &ecad_model::registry::data::Registry) -> Result<(), CmdError> {
        p.at.within(MAX_COORD, "at")?;
        if let Some(t) = &p.toward {
            t.within(MAX_COORD, "toward")?;
        }
        let of_a_cable = p.link.is_some() || p.toward.is_some() || p.members.is_some();
        let of_a_wire = p.caption.is_some() || p.rotation.is_some();
        match (p.cable.is_some(), p.name.is_some()) {
            (true, true) | (false, false) => {
                return Err(CmdError::input("give `cable` for a cable's reference, or `name` for a wire's, one of them"));
            }
            (true, false) if of_a_wire => return Err(CmdError::input("`caption` and `rotation` are of a wire's reference")),
            (false, true) if of_a_cable => return Err(CmdError::input("`link`, `toward` and `members` are of a cable's reference")),
            _ => {}
        }
        if p.toward.is_some() && (p.direction == ReferenceDirection::To || p.link.is_none()) {
            return Err(CmdError::input("`toward` draws the wires that arrive: it needs `direction` `from` and a `link`"));
        }
        if p.members.is_some() && p.toward.is_none() {
            return Err(CmdError::input("`members` needs `toward`"));
        }
        Ok(())
    }

    fn run(p: AddReferenceParams, cx: &mut Cx<'_>) -> Result<Outcome<AddReferenceReply>, CmdError> {
        let at = p.at.within(MAX_COORD, "at")?;
        let page = cx.page.ok_or(CmdError::refused("page view not found"))?;
        match (p.cable, p.name.as_deref()) {
            (Some(cable), _) => match p.toward {
                Some(t) => arriving(cx, page, cable, &p, at, t.within(MAX_COORD, "toward")?),
                None => {
                    let done = cable_end(cx.doc, cx.ids, page, cx.plain.clone(), cable, at, p.direction, p.link)?;
                    let (rep, item, direction) = (done.rep, done.item, p.direction);
                    Ok(Outcome::edit_then("Add reference", done.ops, move |doc| {
                        let mut out = answer(doc, rep, item, page);
                        out.messages = cables::added_lines(doc, cable, direction, rep);
                        out
                    }))
                }
            },
            (None, Some(name)) => arrow(cx, page, name, &p, at),
            (None, None) => Err(CmdError::input("`cable` or `name` is required")),
        }
    }
}

/// What new reference end `rep` of a cable shows in `doc`.
fn answer(doc: &Document, rep: RepresentationId, item: ItemId, page: PageId) -> AddReferenceReply {
    let (text, orphan, partner) = match cables::reference_of(doc, rep) {
        Some(r) => (r.text.clone(), r.orphan, r.partner()),
        None => ("/?".into(), true, None),
    };
    AddReferenceReply {
        reference: rep,
        item,
        page,
        text,
        orphan,
        partner,
        arrow: None,
        slash: None,
        slash_item: None,
        routes: Vec::new(),
        skipped: Vec::new(),
        messages: Vec::new(),
    }
}

/// A cable's From end with the wires that arrive.
fn arriving(
    cx: &mut Cx<'_>, page: PageId, cable: CableId, p: &AddReferenceParams, at: Pt, toward: Pt,
) -> Result<Outcome<AddReferenceReply>, CmdError> {
    let from = match p.link {
        Some(ReferenceLink::Reference(r)) => Some(r),
        Some(ReferenceLink::Auto(_)) | None => None,
    };
    let done = continue_cable(cx.doc, cx.ids, page, cx.plain.clone(), cable, from, p.members.as_deref(), at, toward, cx.tolerance, cx.look)?;
    Ok(Outcome::edit_then("Add reference", done.ops, move |doc| {
        let routes = done.routes.iter().map(|r| StubRow {
            core: r.core + 1,
            points: r.points,
            route: r.route,
            item: r.item,
            free_end: if r.free_end == End::A { FreeEnd::A } else { FreeEnd::B },
        });
        let rep = done.reference.rep;
        AddReferenceReply {
            slash: Some(done.slash_rep),
            slash_item: Some(done.slash_item),
            routes: routes.collect(),
            skipped: done.plan.skipped.iter().map(|(w, why)| SkippedCore { wire: w.clone(), reason: why.reason().to_string() }).collect(),
            messages: cables::continued_lines(doc, page, &done.plan, rep),
            ..answer(doc, rep, done.reference.item, page)
        }
    }))
}

/// Where an arrow stands for a wire end at `at`: a To arrow's tail is there and it points away from the wire, a From
/// arrow's head is there and it points into the wire. With no `rotation` it lies along the loose wire that ends at `at`, or
/// points down where there is none.
///
/// # Errors
/// As [`crate::wires::placing::arrow_tip_local`].
pub fn arrow_place(
    doc: &Document, page: PageId, symbol: crate::continuations::ArrowSymbol, direction: ReferenceDirection, at: Pt, rotation: Option<Degrees>,
) -> Result<Placement, CmdError> {
    let rotation = rotation.map(Radians::from).unwrap_or_else(|| {
        let away = crate::wires::routes::loose_end_direction(doc, page, at);
        away.map_or(Radians(0.0), |d| {
            crate::wires::commands::wires::arrow_rotation(if direction == ReferenceDirection::To { d } else { Pt::new(-d.x, -d.y) })
        })
    });
    let origin = match direction {
        ReferenceDirection::To => at,
        ReferenceDirection::From => crate::wires::placing::origin_for_tip(doc, symbol, at, rotation, false)?,
    };
    Ok(Placement { origin, rotation, mirror: false, scale: 1.0 })
}

/// A wire's reference: an arrow named `name`.
fn arrow(cx: &mut Cx<'_>, page: PageId, name: &str, p: &AddReferenceParams, at: Pt) -> Result<Outcome<AddReferenceReply>, CmdError> {
    let mut aid = crate::wires::continuation_aid(name, p.caption.as_deref())?;
    if let ecad_model::Aid::Continuation { direction, .. } = &mut aid {
        *direction = Some(p.direction);
    }
    let symbol = crate::continuations::arrow_symbol(cx.doc, crate::continuations::PROJECT_CHOICE)?;
    let placement = arrow_place(cx.doc, page, symbol, p.direction, at, p.rotation)?;
    let t = crate::wires::placing::plan_tagless(cx.doc, cx.ids, page, cx.plain.clone(), symbol, placement, aid)?;
    let numbers = NumbersBefore::of(cx.doc, &t.ops);
    let name = name.trim().to_string();
    if let Slot::LastReference(last) = &mut cx.state {
        **last = Some(name.clone());
    }
    let (rep, item, aid, wired, direction) = (t.representation, t.item, t.aid, !t.attached.is_empty(), p.direction);
    Ok(Outcome::edit_then("Add reference", t.ops, move |doc| {
        let ends = crate::continuations::other_ends(doc, rep);
        let word = crate::continuations::direction_word(direction);
        let mut messages = vec![match ends.as_slice() {
            [] => format!("Reference {name} ({word}) placed. It has no other end yet: add the other one with the same name."),
            [one] => format!("Reference {name} ({word}) placed; its other end is at {}.", one.text),
            many => format!("Reference {name} ({word}) placed; it has {} other ends.", many.len()),
        }];
        if !wired {
            messages.push("No wire ends there yet: draw one to it with Wire.".into());
        }
        messages.extend(numbers.kept(doc).map(|k| k.message));
        AddReferenceReply {
            text: ends.first().map(|e| e.text.clone()).unwrap_or_default(),
            orphan: ends.is_empty(),
            partner: ends.first().map(|e| e.rep),
            arrow: Some(aid),
            messages,
            ..answer(doc, rep, item, page)
        }
    }))
}
