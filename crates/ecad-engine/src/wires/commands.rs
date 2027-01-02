//! The session commands `wire` and `joinwires`, and the continuation form of `place`. Their
//! JSON forms commit through [`Project::apply_edit`], which runs the numbering pass.
//!
//! Each command is a thin shim: its params read the JSON, the rules in
//! [`ecad_electrical::wires::commands::wires`] decide, and the shim commits the ops and answers with its typed
//! reply. The wire commands that do not need the session (`nets`, `net`, `wirenumber`, `potential`,
//! `wiresettings`, `renumberwires`, `checks`, `wiretype`, `connect`, `disconnect`) are generic, in
//! [`ecad_electrical::wires::commands`].

use ecad_canvas::Session;
use ecad_electrical::CmdError;
use ecad_electrical::commands::run::{Reply, Request};
use ecad_electrical::wires::by_hand::ByHand;
use ecad_electrical::wires::commands::connect::EndParam;
use ecad_electrical::wires::commands::through::Through;
use ecad_electrical::wires::commands::wires::{self as rules};
use ecad_electrical::wires::dropped::Joined;
use ecad_electrical::wires::joining::JoinHow;
use ecad_electrical::wires::kept_number::{KeptNumber, NumbersBefore};
use ecad_model::connectivity::wiring;
use ecad_model::geometry::units::{Degrees, Radians};
use ecad_model::{ConnectionPointId, ItemId, Op, PageId, Placement, Pt, RouteId, WireId};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::commands::input::{Command, Typed};
use crate::commands::{MAX_WIRE_POINTS, in_project, plain_style};
use crate::project::Project;
use ecad_electrical::commands::input::{Bounded, Point};
use ecad_electrical::symbols::Starter;

/// The commands of this module with a typed input.
pub(crate) const TYPED: &[Typed] =
    &[Typed::of::<Wire>(), Typed::of::<crate::wires::multi::Multiwire>(), Typed::of::<Joinwires>(), Typed::of::<Potentialline>()];

/// `auto` (any case) or nothing: leave it to the net.
fn not_auto(v: Option<String>) -> Option<String> {
    v.filter(|v| !v.trim().eq_ignore_ascii_case("auto"))
}

// ---------------------------------------------------------------- joinwires

/// On the active page, two open ends at `at` become one line; open ends on a line's middle, or three or more
/// ends, land on one line there (a T).
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct JoinwiresParams {
    /// Where the ends meet.
    pub at: Point,
}

/// What `joinwires` did.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
#[serde(tag = "how", rename_all = "lowercase")]
pub enum JoinwiresReply {
    /// Two open ends became one line.
    Merged {
        /// The line that remains.
        route: RouteId,
        /// The line merged into it and removed.
        removed: Vec<RouteId>,
        /// Where they met.
        at: Point,
        /// The number the net keeps and the ones dropped, when it joined nets with different numbers.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        kept_number: Option<KeptNumber>,
    },
    /// Open ends landed on one line (a T).
    Tee {
        /// The line they landed on.
        route: RouteId,
        /// How many ends landed.
        landed: usize,
        /// Where.
        at: Point,
        /// The number the net keeps and the ones dropped, when it joined nets with different numbers.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        kept_number: Option<KeptNumber>,
    },
}
impl Reply for JoinwiresReply {}

/// `joinwires`: join open wire ends where they meet.
pub enum Joinwires {}
impl Request for Joinwires {
    const ID: &'static str = "joinwires";
    type Params = JoinwiresParams;
    type Reply = JoinwiresReply;
}

impl Command for Joinwires {
    fn run(params: JoinwiresParams, s: &mut Session) -> Result<JoinwiresReply, CmdError> {
        in_project(s, |p, pg, page| {
            let quiet = quiet_ends(p, page);
            let done = rules::join_wires(p.ledger.document(), page, params.at.0, &quiet, MAX_WIRE_POINTS)?;
            let (rules::Joined::Merged { ops, .. } | rules::Joined::Tee { ops, .. }) = &done;
            let numbers = NumbersBefore::of(p.ledger.document(), ops);
            Ok(match done {
                rules::Joined::Merged { ops, survivor, removed, at } => {
                    p.apply_edit(pg, "joinwires", "Join wires", ops)?;
                    JoinwiresReply::Merged { route: survivor, removed: vec![removed], at: Point(at), kept_number: numbers.kept(p.ledger.document()) }
                }
                rules::Joined::Tee { ops, route, landed, at } => {
                    p.apply_edit(pg, "joinwires", "Join wires", ops)?;
                    JoinwiresReply::Tee { route, landed, at: Point(at), kept_number: numbers.kept(p.ledger.document()) }
                }
            })
        })
    }
}

// ---------------------------------------------------------------- wire

/// A wire along `points`. Ends on connection points attach; an end on another wire's open end joins it into one
/// line, an end on a line's middle lands there (a T); open ends lying on the new line land on it.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct WireParams {
    /// The route: 2 to 4,096 [x, y] points.
    pub points: Bounded<Point, 2, { MAX_WIRE_POINTS }>,
    /// The wire's potential ("auto" or none: the net's).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub potential: Option<String>,
    /// Join ends that meet other wires (default: the project's `wire.join`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub join: Option<bool>,
    /// The new wire's type, its ID or name ("auto" or none: the net's). Like `colour` and `size` it is by hand on the wire, and
    /// kept only where the line joins two connection points.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wire_type: Option<String>,
    /// The new wire's colour (`BU`, `GN/YE`; none: the potential's).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub colour: Option<String>,
    /// The new wire's size (`2.5`, `18 AWG`; none: the potential's).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<String>,
}

/// Wires `ops`, which draw the lines `drawn` on `page`, into the symbols they run through and gives their wires what is
/// `by_hand`; the ops for both are added to `ops`.
///
/// # Errors
/// As a commit of `ops`, or a line that cannot be cut.
pub(crate) fn wired(
    p: &mut Project, page: PageId, ops: &mut Vec<Op>, drawn: impl IntoIterator<Item = RouteId>, by_hand: &ByHand,
) -> Result<Joined, CmdError> {
    let through = ecad_electrical::wires::dropped::through(&mut p.ledger, &mut p.ids, page, ops)?;
    // The pieces of a line cut at a symbol are new lines.
    let pieces = through.ops.iter().filter_map(|op| if let Op::AddRoute { id, .. } = op { Some(*id) } else { None });
    let lines: Vec<RouteId> = drawn.into_iter().chain(pieces).collect();
    ops.extend(through.ops.iter().cloned());
    let more = by_hand.given(&mut p.ledger, ops, &lines)?;
    ops.extend(more);
    Ok(through)
}

/// An end of the new line on a connection point.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct Attached {
    /// Which end.
    pub end: EndParam,
    /// The connection point it is on.
    pub connection_point: ConnectionPointId,
}

/// An end of the new line that met another line.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct JoinedEnd {
    /// Which end.
    pub end: EndParam,
    /// The line it met.
    pub route: RouteId,
    /// How.
    pub how: JoinHow,
}

/// Another line's open end that landed on the new line (a T).
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct Tee {
    /// Where.
    pub at: Point,
    /// The line whose end landed there.
    pub route: RouteId,
}

/// What `wire` drew.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct WireReply {
    /// The line the drawn points now belong to: a new one, or the one it extends.
    pub route: RouteId,
    /// The wire it carries (none: it connects nothing yet).
    pub wire: Option<WireId>,
    /// The line's drawing item.
    pub item: ItemId,
    /// False when the drawn points were merged into an existing line.
    pub created: bool,
    /// Its ends on connection points.
    pub attached: Vec<Attached>,
    /// The potential given.
    pub potential: Option<String>,
    /// The wire's number.
    pub number: Option<String>,
    /// Its ends that met other lines.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub joined: Vec<JoinedEnd>,
    /// Lines merged into it and removed.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub removed: Vec<RouteId>,
    /// Other lines' open ends that landed on it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tees: Vec<Tee>,
    /// The number the net keeps and the ones dropped, when it joined nets with different numbers.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kept_number: Option<KeptNumber>,
    /// The symbols it runs through.
    #[serde(flatten)]
    pub through: Through,
}
impl Reply for WireReply {}

/// `wire`: draw a wire.
pub enum Wire {}
impl Request for Wire {
    const ID: &'static str = "wire";
    type Params = WireParams;
    type Reply = WireReply;
}

impl Command for Wire {
    fn run(params: WireParams, s: &mut Session) -> Result<WireReply, CmdError> {
        let potential = match not_auto(params.potential) {
            Some(v) => wiring::valid_text("potential", Some(&v)).map_err(|e| CmdError::refused(e.to_string()))?,
            None => None,
        };
        let join = params.join;
        let points: Vec<Pt> = params.points.0.into_iter().map(|p| p.0).collect();
        let wire_type = not_auto(params.wire_type);
        let (colour, size) = (params.colour, params.size);
        in_project(s, |p, pg, page| {
            let style = plain_style(p);
            let quiet = quiet_ends(p, page);
            let join = join.unwrap_or_else(|| rules::join_by_default(p.ledger.document()));
            let input = ecad_electrical::wires::joining::WireInput {
                page,
                style,
                points,
                potential: potential.as_deref(),
                join,
                tol: p.tolerance,
                quiet: &quiet,
                max_points: MAX_WIRE_POINTS,
            };
            let doc = p.ledger.document();
            let by_hand = ByHand::read(doc, wire_type.as_deref(), colour.as_deref(), size.as_deref())?;
            let mut plan = ecad_electrical::wires::joining::plan_wire(doc, &mut p.ids, input)?;
            let through = wired(p, page, &mut plan.ops, [plan.route], &by_hand)?;
            let numbers = NumbersBefore::of(p.ledger.document(), &plan.ops);
            p.apply_edit(pg, "wire", "Wire", std::mem::take(&mut plan.ops))?;
            let doc = p.ledger.document();
            let wire = plan.wire.filter(|w| doc.wires().contains_key(w)).or_else(|| ecad_electrical::wires::routes::wire_of_route(doc, plan.route));
            let number = wire.and_then(|w| rules::number_of(doc, w));
            Ok(WireReply {
                route: plan.route,
                wire,
                item: plan.item,
                created: plan.created,
                attached: plan.attached.iter().map(|(e, t)| Attached { end: (*e).into(), connection_point: *t }).collect(),
                potential,
                number,
                joined: plan.joined.iter().map(|(e, x, how)| JoinedEnd { end: (*e).into(), route: *x, how: *how }).collect(),
                removed: plan.removed.clone(),
                tees: plan.tees.iter().map(|(at, x)| Tee { at: Point(*at), route: *x }).collect(),
                kept_number: numbers.kept(doc),
                through: ecad_electrical::wires::cut_words::through(doc, &through),
            })
        })
    }
}

// ---------------------------------------------------------------- potentialline

/// A potential drawn as one straight line, level or upright, for wires to hang from: a wire ending on it joins the potential.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PotentiallineParams {
    /// The potential's name (`24V`).
    pub potential: String,
    /// Where it starts.
    pub from: Point,
    /// Where it ends; the longer way across or up is taken.
    pub to: Point,
}

/// `potentialline`: draw a potential as a line.
pub enum Potentialline {}
impl Request for Potentialline {
    const ID: &'static str = "potentialline";
    type Params = PotentiallineParams;
    type Reply = WireReply;
}

impl Command for Potentialline {
    fn run(params: PotentiallineParams, s: &mut Session) -> Result<WireReply, CmdError> {
        let name = params.potential.trim().to_owned();
        if name.is_empty() || name.eq_ignore_ascii_case("auto") {
            return Err(CmdError::refused("Name the potential to draw (24V)."));
        }
        let points = Bounded(vec![params.from, Point(ecad_electrical::wires::router::squared(params.from.0, params.to.0))]);
        Wire::run(WireParams { points, potential: Some(name), join: None, wire_type: None, colour: None, size: None }, s)
    }
}

// ---------------------------------------------------------------- helpers for other modules

/// For the Wire tool: the potentials a person can choose (`auto` and the table's names).
pub(crate) fn potential_choices(p: &Project) -> Vec<String> {
    let mut v = vec!["auto".to_string()];
    v.extend(p.ledger.document().settings().wiring.potentials.iter().map(|x| x.name.to_string()));
    v
}

/// The quiet wire ends on `page` (cable reference ends): never joined. Derived
/// from the document, not from what is on screen; only a page with a
/// cable reference has any, so other pages cost nothing.
pub(crate) fn quiet_ends(p: &Project, page: PageId) -> Vec<Pt> {
    crate::wires::draw::quiet_ends_of(p.ledger.document(), page, &p.display.views, p.tolerance)
}

// ---------------------------------------------------------------- place (the continuation form)

/// `place {symbol: "continuation", at, rotation?, mirror?, name, caption?}`: a continuation, a
/// drawing aid, part of `place`
/// ([`crate::devices::commands::PlaceParams`]).
pub(crate) fn place_tagless(
    s: &mut Session, params: &crate::devices::commands::PlaceParams, symbol: ecad_electrical::continuations::ArrowSymbol, at: Pt, degrees: Degrees,
    mirror: bool,
) -> Result<ecad_electrical::devices::commands::place::PlacedContinuation, CmdError> {
    use ecad_electrical::devices::commands::place::{Attached, PlacedContinuation};
    let starter: &'static Starter = match symbol {
        ecad_electrical::continuations::ArrowSymbol::Starter(s) => s,
        ecad_electrical::continuations::ArrowSymbol::Project(_) => ecad_electrical::wires::continuation_starter(),
    };
    let joins = params.device.is_some() || params.tag.is_some();
    let (name, caption) = ecad_electrical::devices::commands::place::tagless(starter, joins, params.name.as_deref(), params.caption.as_deref())?;
    in_project(s, |p, pg, page| {
        let style = plain_style(p);
        let doc = p.ledger.document();
        let aid = ecad_electrical::wires::continuation_aid(name.as_deref().unwrap_or_default(), caption.as_deref())?;
        let rotation = Radians::from(degrees);
        // `tip`: `at` is where the arrow's head goes (an arrow pointing into the wire that starts there), not its tail.
        let origin =
            if params.tip.unwrap_or(false) { ecad_electrical::wires::placing::origin_for_tip(doc, symbol, at, rotation, mirror)? } else { at };
        let placement = Placement { origin, rotation, mirror, scale: ecad_electrical::symbols::drawn_scale(doc) };
        let t = ecad_electrical::wires::placing::plan_tagless(doc, &mut p.ids, page, style, symbol, placement, aid)?;
        let numbers = NumbersBefore::of(doc, &t.ops);
        p.apply_edit(pg, "place", starter.name, t.ops.clone())?;
        if let Some(n) = &name {
            p.defaults.last_continuation = Some(n.clone());
        }
        Ok(PlacedContinuation {
            aid: t.aid,
            representation: t.representation,
            item: t.item,
            definition: t.definition,
            symbol: starter.key.to_string(),
            connection_point: t.connection_point,
            name,
            caption,
            attached: t.attached.iter().map(|(route, end)| Attached { route: *route, end: *end }).collect(),
            kept_number: numbers.kept(p.ledger.document()),
        })
    })
}
