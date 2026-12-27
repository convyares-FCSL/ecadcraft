//! The rules of the cable reference commands: `cablereference` (a reference
//! end), `cablecontinue` (the cable's second drawing) and `cablegoto` (the other end). Each reads
//! the document and returns the ops to commit and what to report; the derivations themselves are
//! [`crate::references::cables`].
//!
//! Excludes: opening pages and moving the view (`cablegoto`'s engine half), the interactive forms
//! and the JSON.

use std::collections::BTreeMap;

use ecad_model::{
    CableId, ConnectionPointId, Document, End, Form, IdAllocator, Item, ItemId, ItemKind, Op, PageId, Primitive, Pt, Representation,
    RepresentationId, RouteEnd, RouteId, Style, Subject, WireId,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::commands::input::Point;
use crate::commands::run::{Access, Cx, Generic, Outcome, Pages, Reply, Request};
use crate::error::CmdError;
use crate::references::cables::{self, Plan};

/// A new reference end: its Point item and its representation.
#[derive(Debug, Clone, PartialEq)]
pub struct Referenced {
    pub item: ItemId,
    pub rep: RepresentationId,
    pub ops: Vec<Op>,
}

/// The reference end's Point at `at` on `page` and its `reference` representation of `cable`.
fn reference_ops(ids: &mut IdAllocator, page: PageId, style: Style, cable: CableId, at: Pt) -> Referenced {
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
                form: Form::Drawn,
                role: ecad_model::Role::Reference,
                items: vec![item],
                connection_points: BTreeMap::new(),
                locked: false,
            },
        },
    ];
    Referenced { item, rep, ops }
}

/// `cablereference`: the ops of a reference end of `cable` on `page` at `at`.
///
/// # Errors
/// No such cable; the cable has the most references it can, or has no wire drawn here.
pub fn reference(doc: &Document, ids: &mut IdAllocator, page: PageId, style: Style, cable: CableId, at: Pt) -> Result<Referenced, CmdError> {
    cables::check_reference(doc, page, cable)?;
    Ok(reference_ops(ids, page, style, cable, at))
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

/// What `cablecontinue` adds.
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

/// `cablecontinue`: the next drawing of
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
    let mut reference = reference_ops(ids, page, style.clone(), cable, at);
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

/// The other end of a reference, as `cablegoto` goes to it.
#[derive(Debug, Clone, PartialEq)]
pub struct OtherEnd {
    /// Its page.
    pub page: PageId,
    /// Its reference representation.
    pub reference: RepresentationId,
    /// Its Point item.
    pub item: ItemId,
    pub at: Pt,
    /// `Page 3, at the other end of cable -W01 (…).`
    pub message: String,
}

/// `cablegoto`: the other end of `reference`.
///
/// # Errors
/// No such reference; it has no other end, or the other end cannot be located.
pub fn other_end(doc: &Document, reference: RepresentationId) -> Result<OtherEnd, CmdError> {
    const NO_OTHER: &str = "this reference has no other end";
    const NOT_LOCATED: &str = "the other end cannot be located";
    let references = cables::all(doc);
    let here = references.iter().find(|r| r.reference == reference).ok_or(CmdError::NotFound(ecad_model::Noun::Reference))?;
    let other = here.partner().ok_or(CmdError::refused(NO_OTHER))?;
    let there = references.iter().find(|r| r.reference == other).ok_or(CmdError::refused(NO_OTHER))?;
    let item = there.item.ok_or(CmdError::refused(NOT_LOCATED))?;
    let at = there.at.ok_or(CmdError::refused(NOT_LOCATED))?;
    let message = format!(
        "{}, at the other end of cable {} ({}).",
        cables::page_words(doc, there.page).replacen("page", "Page", 1),
        crate::cables::cable_title(doc, there.cable),
        there.locator()
    );
    Ok(OtherEnd { page: there.page, reference: other, item, at, message })
}

// ---------------------------------------------------------------------------------------------
// The commands (generic: crate::commands::run). `cablegoto` opens a page, zooms and selects, and
// stays the engine's.

/// A reference's text, whether it is an orphan, and its partner, as `doc` shows them.
fn reference_fields(doc: &Document, reference: RepresentationId) -> (String, bool, Option<RepresentationId>) {
    match cables::reference_of(doc, reference) {
        Some(r) => (r.text.clone(), r.orphan, r.partner()),
        None => ("/?".into(), true, None),
    }
}

/// A reference end of the cable on the active page, at `at`, in one transaction: one for each place the cable leaves
/// the page. Refused when it has no wire drawn here.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CableReferenceParams {
    /// The cable.
    pub cable: CableId,
    /// Where the reference end goes.
    pub at: Point,
}

/// The cable's next drawing, on the active page, in one transaction: a reference end at `at`; for each
/// continued core a named point on each reference, the source line landed on the one there and a stub from the
/// one here to a free end; then a slash across the stubs. Once a stub lands on a device point, one wire runs from
/// device point to device point across the pages.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CablecontinueParams {
    /// The cable.
    pub cable: CableId,
    /// Where the reference end goes.
    pub at: Point,
    /// The direction the stubs leave in.
    pub toward: Point,
    /// The reference it goes on from (default: the first waiting for its other end that a core can go on from).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<RepresentationId>,
    /// The cores that continue, in order, each by its wire or, with no wire yet, its line (default
    /// every one that can).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub members: Option<Vec<WireId>>,
}

/// Every cable reference, or one cable's. Read only.
#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CablereferencesParams {
    /// Only this cable's references.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cable: Option<CableId>,
}

/// `cablereference`'s answer: the new reference end and what it shows.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct CableReferenceReply {
    /// The reference end.
    pub reference: RepresentationId,
    /// Its Point item.
    pub item: ItemId,
    /// Its page.
    pub page: PageId,
    /// The text it shows.
    pub text: String,
    /// Whether it has no other end yet.
    pub orphan: bool,
    /// Its other end.
    pub partner: Option<RepresentationId>,
}
impl Reply for CableReferenceReply {}

/// `cablereference`: a reference end of a cable.
pub enum Cablereference {}
impl Request for Cablereference {
    const ID: &'static str = "cablereference";
    type Params = CableReferenceParams;
    type Reply = CableReferenceReply;
}

impl Generic for Cablereference {
    const TITLE: &'static str = "Cable Reference";

    fn check(p: &CableReferenceParams, _registry: &ecad_model::registry::data::Registry) -> Result<(), CmdError> {
        p.at.within(crate::commands::input::MAX_COORD, "at").map(|_| ())
    }

    fn run(p: CableReferenceParams, cx: &mut Cx<'_>) -> Result<Outcome<CableReferenceReply>, CmdError> {
        let at = p.at.within(crate::commands::input::MAX_COORD, "at")?;
        let page = cx.page.ok_or(CmdError::refused("page view not found"))?;
        let done = reference(cx.doc, cx.ids, page, cx.plain.clone(), p.cable, at)?;
        let (rep, item) = (done.rep, done.item);
        Ok(Outcome::edit_then("Cable reference", done.ops, move |doc| {
            let (text, orphan, partner) = reference_fields(doc, rep);
            CableReferenceReply { reference: rep, item, page, text, orphan, partner }
        }))
    }
}

/// `cablecontinue`'s answer: the new reference end, its stubs and slash, and what it shows.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct CablecontinueReply {
    /// The new reference end.
    pub reference: RepresentationId,
    /// Its Point item.
    pub item: ItemId,
    /// The slash across the stubs.
    pub slash: RepresentationId,
    /// The slash's item.
    pub slash_item: ItemId,
    /// The stubs, one per continued core.
    pub routes: Vec<StubRow>,
    /// The cores that do not continue, and why.
    pub skipped: Vec<SkippedCore>,
    /// The text the reference shows.
    pub text: String,
    /// Its other end.
    pub partner: Option<RepresentationId>,
    /// What to tell the person, a line each.
    pub messages: Vec<String>,
}
impl Reply for CablecontinueReply {}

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

/// `cablecontinue`: the cable's next drawing.
pub enum Cablecontinue {}
impl Request for Cablecontinue {
    const ID: &'static str = "cablecontinue";
    type Params = CablecontinueParams;
    type Reply = CablecontinueReply;
}

impl Generic for Cablecontinue {
    const TITLE: &'static str = "Cable from Reference";

    fn check(p: &CablecontinueParams, _registry: &ecad_model::registry::data::Registry) -> Result<(), CmdError> {
        p.at.within(crate::commands::input::MAX_COORD, "at")?;
        p.toward.within(crate::commands::input::MAX_COORD, "toward").map(|_| ())
    }

    fn run(p: CablecontinueParams, cx: &mut Cx<'_>) -> Result<Outcome<CablecontinueReply>, CmdError> {
        let at = p.at.within(crate::commands::input::MAX_COORD, "at")?;
        let toward = p.toward.within(crate::commands::input::MAX_COORD, "toward")?;
        let page = cx.page.ok_or(CmdError::refused("page view not found"))?;
        let done = continue_cable(cx.doc, cx.ids, page, cx.plain.clone(), p.cable, p.from, p.members.as_deref(), at, toward, cx.tolerance, cx.look)?;
        let rep = done.reference.rep;
        let item = done.reference.item;
        let (slash, slash_item) = (done.slash_rep, done.slash_item);
        let routes: Vec<StubRow> = done
            .routes
            .iter()
            .map(|r| StubRow {
                core: r.core + 1,
                points: r.points,
                route: r.route,
                item: r.item,
                free_end: if r.free_end == End::A { FreeEnd::A } else { FreeEnd::B },
            })
            .collect();
        let skipped: Vec<SkippedCore> =
            done.plan.skipped.iter().map(|(w, why)| SkippedCore { wire: w.clone(), reason: why.reason().to_string() }).collect();
        let plan = done.plan;
        Ok(Outcome::edit_then("Cable from reference", done.ops, move |doc| {
            let (text, _, partner) = reference_fields(doc, rep);
            CablecontinueReply {
                reference: rep,
                item,
                slash,
                slash_item,
                routes,
                skipped,
                text,
                partner,
                messages: cables::continued_lines(doc, page, &plan, rep),
            }
        }))
    }
}

/// `cablereferences`' answer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct CablereferencesReply {
    /// The references, in page order, then column, then ID.
    pub references: Vec<cables::CableReferenceRow>,
}
impl Reply for CablereferencesReply {}

/// `cablereferences`: the cable references.
pub enum Cablereferences {}
impl Request for Cablereferences {
    const ID: &'static str = "cablereferences";
    type Params = CablereferencesParams;
    type Reply = CablereferencesReply;
}

impl Generic for Cablereferences {
    const TITLE: &'static str = "List Cable References";
    const PAGES: Pages = Pages::Any;
    const ACCESS: Access = Access::Reads;

    fn run(p: CablereferencesParams, cx: &mut Cx<'_>) -> Result<Outcome<CablereferencesReply>, CmdError> {
        let doc = cx.doc;
        if let Some(k) = p.cable
            && !doc.cables().contains_key(&k)
        {
            return Err(CmdError::NotFound(ecad_model::Noun::Cable));
        }
        let references: Vec<_> = cables::all(doc).into_iter().filter(|r| p.cable.is_none_or(|k| r.cable == k)).collect();
        Ok(Outcome::answer(CablereferencesReply { references: cables::reference_rows(doc, &references) }))
    }
}
