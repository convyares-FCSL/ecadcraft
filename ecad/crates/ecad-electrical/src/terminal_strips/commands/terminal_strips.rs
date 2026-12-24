//! The rules of the commands: Place Terminals (`terminalblocks`, one terminal block or level on each
//! wire a line crosses), Draw Bridge (`bridge`), and the paging of the terminal plan (`stripplan`).
//! Each function reads the document and returns the ops to commit and what to report. `bridge`
//! needs the session (the engine's `terminal_strips::commands` reads the parameters, builds the
//! reports, commits and answers in JSON); `terminalblocks` and `stripplan` are generic commands
//! ([`super::place_blocks::TerminalBlocks`], [`super::reads::Stripplan`]).

use super::plan::FieldGroup;
use ecad_model::PointKey;
use ecad_model::geometry::units::Radians;
use std::collections::BTreeMap;

use ecad_model::{
    ConnectionPoint, ConnectionPointId, DefinitionId, DeviceId, Document, Form, IdAllocator, Item, ItemId, ItemKind, Ledger, Noun, Op, PageId,
    Placement, Pt, Representation, RepresentationId, RouteEnd, RouteId, Style, Subject, SymbolInstance, WireId,
};

use crate::connectors::{Land, strip_connection_point_at};
use crate::devices::tags::TagHigh;
use crate::error::CmdError;
use crate::terminal_strips::terminal_blocks as tt;
use crate::terminal_strips::{self, connection_point_words};
use crate::wires::placing::OnRoute;

/// Most wires one Place Terminals line lands on.
pub const MAX_FENCE: usize = 200;
/// How far a bridge's staple stands off its terminals, in millimetres.
pub(crate) const BRIDGE_STANDOFF: f64 = 4.0;

/// The definition ID of starter `s` in `doc`, embedding it in `ops` when it is not yet there.
///
/// # Errors
/// The starter's definition could not be built.
pub fn definition_for(doc: &Document, ids: &mut IdAllocator, s: &crate::symbols::Starter, ops: &mut Vec<Op>) -> Result<DefinitionId, CmdError> {
    if let Some(d) = crate::symbols::catalogue::embedded(doc, s) {
        return Ok(d);
    }
    if let Some(d) = ops.iter().find_map(|o| match o {
        Op::EmbedDefinition { id, definition } if crate::symbols::catalogue::of_definition(definition).is_some_and(|x| x.key == s.key) => Some(*id),
        _ => None,
    }) {
        return Ok(d);
    }
    let d: DefinitionId = ids.fresh();
    ops.push(Op::EmbedDefinition { id: d, definition: s.definition()?.clone() });
    Ok(d)
}

/// How a terminal of `starter` placed at `placement` sits on the wire it lands on, and the places its labels take there.
/// On a wire that runs across the page it lies along the wire, clamp 1 on the left and clamp 2 on the right: turned a
/// quarter and mirrored, so its top goes to the left and its right side to the bottom, where its number and a PE
/// terminal's earth mark are clear of the wire. A turn asked for (any but 0) is kept. A whole multi-level terminal has its
/// clamps left and right already, so it is turned on a wire that runs down instead, clamp 1 at the top and its levels from
/// left to right; its numbers go below right of clamp 2, clear of the wires that leave it.
pub fn on_the_wire(doc: &Document, starter: &crate::symbols::Starter, on: &OnRoute, placement: Placement) -> (Placement, ecad_model::TextPlaces) {
    let mut texts = ecad_model::TextPlaces::default();
    let along = crate::connectors::commands::along_wire(doc, on);
    if placement.rotation.0 != 0.0 {
        return (placement, texts);
    }
    if let (Some((ty, None)), Ok(d)) = (tt::of_starter(starter.key), starter.definition())
        && ty.multi()
    {
        let below = ecad_model::TextPlace { place: Some(ecad_model::Place::Anchor(ecad_model::Compass8::Se)), ..Default::default() };
        texts.labels = d.connection_points.iter().map(|p| (p.key.clone(), below)).collect();
        let down = Placement { rotation: Radians(std::f64::consts::FRAC_PI_2), mirror: !placement.mirror, ..placement };
        return (if along.0 == 0.0 { down } else { placement }, texts);
    }
    if along.0 == 0.0 {
        return (placement, texts);
    }
    (Placement { rotation: along, mirror: !placement.mirror, ..placement }, texts)
}

/// Plan one terminal symbol of `strip` labelled `label` at `placement` (a join: its own connection
/// point keyed by its label, as joins are). `first`: a new strip's first symbol, which shows
/// the definition's own point. Every symbol's role is its starter's part; `pe`: its point is a
/// protective earth point (a PE terminal block).
#[allow(clippy::too_many_arguments)]
fn terminal_block_symbol(
    ids: &mut IdAllocator, page: PageId, style: Style, def: DefinitionId, strip: DeviceId, label: &ecad_model::PointLabel, placement: Placement,
    first: bool, role: ecad_model::Role, pe: bool, ops: &mut Vec<Op>,
) -> ConnectionPointId {
    let (t, item, rep): (ConnectionPointId, ItemId, RepresentationId) = (ids.fresh(), ids.fresh(), ids.fresh());
    let key = PointKey::Def(if first { "1".to_string() } else { label.to_string() });
    ops.push(Op::AddConnectionPoint {
        id: t,
        connection_point: ConnectionPoint {
            owner: strip.into(),
            label: Some(label.clone()),
            key: Some(key),
            accepts: Default::default(),
            protective_earth: pe,
            role: None,
        },
    });
    ops.push(Op::AddItem { id: item, item: Item { page, style, kind: ItemKind::Symbol(SymbolInstance { definition: def, placement }) } });
    let mut cps = BTreeMap::new();
    if !first {
        cps.insert(t, Pt::new(0.0, 0.0));
    }
    ops.push(Op::LinkRepresentation {
        id: rep,
        rep: Representation {
            texts: Default::default(),
            description: None,
            subject: Subject::Device(strip),
            page,
            form: Form::Symbol,
            role,
            items: vec![item],
            connection_points: cps,
        },
    });
    t
}

/// A planned Place Terminals line.
#[derive(Debug, Clone)]
pub struct Fence {
    pub ops: Vec<Op>,
    pub strip: DeviceId,
    pub tag: String,
    /// (terminal, label, route, its new second part) in crossing order.
    pub placed: Vec<(ConnectionPointId, String, RouteId, RouteId)>,
    /// Wires skipped because a terminal of the strip is already there.
    pub skipped: usize,
}

/// Plan Place Terminals from `from` to `to` on `page`.
///
/// # Errors
/// No wire crossed, more than [`MAX_FENCE`], an unknown strip, or a refusal of one landing.
#[allow(clippy::too_many_arguments)]
pub fn plan_fence(
    ledger: &Ledger, ids: &mut IdAllocator, high: &mut TagHigh, page: PageId, style: Style, strip: Option<DeviceId>, pe: bool, from: Pt, to: Pt,
    tol: f64,
) -> Result<Fence, CmdError> {
    let ty =
        if pe { tt::by_key(crate::symbols::StarterKey::TerminalBlockPe) } else { Some(tt::feedthrough()) }.ok_or(CmdError::refused("no PE type"))?;
    plan_fence_typed(ledger, ids, high, page, style, strip, FenceKind { ty, level: Some(1), position: None }, from, to, tol)
}

/// What a Place Terminals line places.
#[derive(Debug, Clone)]
pub(crate) struct FenceKind {
    pub ty: &'static tt::BlockType,
    /// The level (`None`: whole-terminal symbols).
    pub level: Option<u32>,
    /// The position typed at the prompt, for the first crossing.
    pub position: Option<String>,
}

/// [`plan_fence`] for any terminal type and level.
///
/// # Errors
/// As [`plan_fence`], and a named position that cannot take the level.
#[allow(clippy::too_many_arguments)]
pub(crate) fn plan_fence_typed(
    ledger: &Ledger, ids: &mut IdAllocator, high: &mut TagHigh, page: PageId, style: Style, strip: Option<DeviceId>, kind: FenceKind, from: Pt,
    to: Pt, tol: f64,
) -> Result<Fence, CmdError> {
    let doc = ledger.document();
    let found = crate::cables::slash::crossings(doc, page, from, to, tol);
    if found.members.len() > MAX_FENCE {
        return Err(CmdError::refused(format!("That line crosses {} wires; at most {MAX_FENCE} at once. Draw a shorter line.", found.members.len())));
    }
    let legacy = kind.ty.legacy();
    let starter = crate::symbols::catalogue::starter(kind.ty.starter_key(kind.level));
    if let Some(c) = strip
        && terminal_strips::strip_of(doc, c).is_none()
    {
        return Err(CmdError::refused("That device is not a terminal strip. Press Enter for a new strip, or type the tag of one (-X01)."));
    }
    let mut ops = Vec::new();
    let def = definition_for(doc, ids, starter, &mut ops)?;
    let mut crossings = Vec::new();
    let mut skipped = 0;
    for m in &found.members {
        if let Some(x) = strip_connection_point_at(doc, page, m.at)
            && strip.is_some_and(|c| doc.connection_points().get(&x).is_some_and(|t| t.device() == Some(c)))
        {
            skipped += 1;
            continue;
        }
        crossings.push(*m);
    }
    if crossings.is_empty() {
        return Err(CmdError::refused(if skipped > 0 {
            "Every wire the line crosses already has a terminal of this strip there."
        } else {
            "The line crosses no wire. Draw it across the wires to land."
        }));
    }
    let mut chooser = tt::Chooser::new(doc, strip);
    let existing = strip;
    let (strip, tag, mut next, mut first_main) = match strip {
        Some(c) => (c, crate::devices::tags::tag_words(doc, c), tt::highest_number(doc, c) + 1, false),
        None => {
            let c: DeviceId = ids.fresh();
            // A provisional `-X?n` when provisional tags are on, as Place gives.
            let given = high.next_auto(ledger, &crate::devices::prefix_for(doc, starter))?;
            ops.push(Op::CreateDevice {
                id: c,
                device: crate::devices::with_given(crate::terminal_strips::terminal_blocks::new_block_device(starter, def), &given)?,
            });
            (c, given.shown(), 1, legacy)
        }
    };
    let mut placed = Vec::new();
    let mut named = kind.position.clone();
    let on_wire = |e: CmdError, c: ecad_model::CorePosition| CmdError::refused(format!("{e} ({})", crate::cables::slash::position_name(doc, c)));
    // The routes the terminals change, planned together: a wire teed onto two crossed leads changes once.
    let mut edits = crate::wires::routes::RouteEdits::new(doc);
    for m in crossings {
        let on = crate::wires::placing::on_route_of(doc, m.route, m.at).ok_or(CmdError::refused("A crossed wire has no route here."))?;
        let edged =
            starter.definition().is_ok_and(|d| !d.connection_points.is_empty() && d.connection_points.iter().all(|td| td.key.edge().is_some()));
        let upright = Placement { origin: m.at, rotation: Radians(0.0), mirror: false, scale: 1.0 };
        let (placement, texts) = on_the_wire(doc, starter, &on, upright);
        if legacy && edged {
            let position = legacy_position(doc, existing, &tag, &placed, &mut next, named.take())?;
            let shown = level_symbol(ids, page, style.clone(), def, starter, strip, &position, placement, texts, &mut ops)?;
            let land = land_level_in(doc, ids, on, &shown, placement, &mut edits).map_err(|e| on_wire(e, m.position))?;
            ops.extend(land.ops);
            let t = shown.first().map(|(_, t, _)| *t).ok_or(CmdError::refused("The symbol has no connection point."))?;
            placed.push((t, position, land.route, land.new));
            first_main = false;
            continue;
        } else if legacy {
            let label = crate::devices::point_label(&legacy_position(doc, existing, &tag, &placed, &mut next, named.take())?)?;
            let t = terminal_block_symbol(
                ids,
                page,
                style.clone(),
                def,
                strip,
                &label,
                placement,
                first_main,
                ecad_model::Role::Part(starter.part_role()),
                starter.key == crate::terminal_strips::PE_KEY,
                &mut ops,
            );
            first_main = false;
            let land = crate::connectors::plan_land_in(doc, ids, on, t, &mut edits).map_err(|e| on_wire(e, m.position))?;
            ops.extend(land.ops);
            placed.push((t, label.to_string(), land.route, land.new));
            continue;
        }
        let position = chooser.choose(doc, existing, kind.ty, kind.level, named.take().as_deref())?;
        let shown = level_symbol(ids, page, style.clone(), def, starter, strip, &position, placement, texts, &mut ops)?;
        let land = land_level_in(doc, ids, on, &shown, placement, &mut edits).map_err(|e| on_wire(e, m.position))?;
        ops.extend(land.ops);
        let t = shown.first().map(|(_, t, _)| *t).ok_or(CmdError::refused("The symbol has no connection point."))?;
        placed.push((t, position, land.route, land.new));
    }
    ops.extend(edits.ops());
    Ok(Fence { ops, strip, tag, placed, skipped })
}

/// The position of the next feed-through or PE terminal: the given one for the first crossing (refused when strip
/// `existing` or this placement has it; a number makes the next crossings count on from it), else `next`, past any
/// number already drawn.
///
/// # Errors
/// A given position the strip already has.
fn legacy_position(
    doc: &Document, existing: Option<DeviceId>, tag: &str, placed: &[(ConnectionPointId, String, RouteId, RouteId)], next: &mut u64,
    given: Option<String>,
) -> Result<String, CmdError> {
    let taken = |label: &str| {
        placed.iter().any(|(_, l, _, _)| l == label)
            || existing.is_some_and(|c| doc.connection_points_of(c).any(|(_, t)| t.label.as_deref() == Some(label)))
    };
    if let Some(name) = given.as_deref().map(str::trim).filter(|x| !x.is_empty()) {
        if taken(name) {
            return Err(CmdError::refused(format!(
                "{tag}:{name} is already drawn. A terminal block makes a new position; pick another, or press Enter for the next one."
            )));
        }
        if let Ok(n) = name.parse::<u64>() {
            *next = n + 1;
        }
        return Ok(name.to_string());
    }
    while taken(&next.to_string()) {
        *next += 1;
    }
    let label = next.to_string();
    *next += 1;
    Ok(label)
}

/// Plan one level symbol (or a whole terminal) of `strip` at position `position`:
/// one terminal per definition point, labelled with the position and keyed by the point, shown
/// through explicit connection points, its texts at `texts`. Returns (key, terminal, local point) in definition order.
///
/// # Errors
/// The starter's definition could not be built.
#[allow(clippy::too_many_arguments)]
pub fn level_symbol(
    ids: &mut IdAllocator, page: PageId, style: Style, def: DefinitionId, starter: &crate::symbols::Starter, strip: DeviceId, position: &str,
    placement: Placement, texts: ecad_model::TextPlaces, ops: &mut Vec<Op>,
) -> Result<Vec<(PointKey, ConnectionPointId, Pt)>, CmdError> {
    let d = starter.definition()?;
    let (item, rep): (ItemId, RepresentationId) = (ids.fresh(), ids.fresh());
    let mut cps = BTreeMap::new();
    let mut out = Vec::new();
    for td in &d.connection_points {
        let t: ConnectionPointId = ids.fresh();
        ops.push(Op::AddConnectionPoint {
            id: t,
            connection_point: ConnectionPoint {
                owner: strip.into(),
                label: Some(crate::devices::point_label(position)?),
                key: Some(td.key.clone()),
                accepts: td.accepts,
                protective_earth: crate::symbols::seeds_pe(d, &td.key),
                role: None,
            },
        });
        cps.insert(t, td.at);
        out.push((td.key.clone(), t, td.at));
    }
    ops.push(Op::AddItem { id: item, item: Item { page, style, kind: ItemKind::Symbol(SymbolInstance { definition: def, placement }) } });
    ops.push(Op::LinkRepresentation {
        id: rep,
        rep: Representation {
            texts,
            description: None,
            subject: Subject::Device(strip),
            page,
            form: Form::Symbol,
            role: ecad_model::Role::Part(starter.part_role()),
            items: vec![item],
            connection_points: cps,
        },
    });
    Ok(out)
}

/// Land a level symbol on its route: the route is split at the symbol into two parts, each ending on the clamp of the
/// symbol's first level that faces it (a disconnect or fuse level then breaks the net there; a level whose clamps are
/// bridged stays one net), each drawn to its point, so neither runs inside the symbol. The commit's rewrite makes the
/// wires. A symbol with one point lands as a one-point terminal block does.
///
/// # Errors
/// [`crate::connectors::plan_land`]'s.
pub fn land_level(
    doc: &Document, ids: &mut IdAllocator, on: OnRoute, shown: &[(PointKey, ConnectionPointId, Pt)], placement: Placement,
) -> Result<Land, CmdError> {
    let mut edits = crate::wires::routes::RouteEdits::new(doc);
    let mut land = land_level_in(doc, ids, on, shown, placement, &mut edits)?;
    land.ops.extend(edits.ops());
    Ok(land)
}

/// [`land_level`] with its changes to existing routes added to `edits`, shared by the terminals of one transaction (a
/// wire teed onto two crossed leads changes once); the caller adds `edits.ops()` after the terminals' ops.
///
/// # Errors
/// As [`land_level`].
pub(crate) fn land_level_in(
    doc: &Document, ids: &mut IdAllocator, on: OnRoute, shown: &[(PointKey, ConnectionPointId, Pt)], placement: Placement,
    edits: &mut crate::wires::routes::RouteEdits<'_>,
) -> Result<Land, CmdError> {
    let first = shown.first().map(|(_, t, _)| *t).ok_or(CmdError::refused("The symbol has no connection point."))?;
    let level = |k: &PointKey| ecad_model::connectivity::jumper_bars::level_of_key(Some(k)).map_or(1, |(n, _)| n);
    let lowest = shown.iter().map(|(k, _, _)| level(k)).min().unwrap_or(1);
    let clamps: Vec<(ConnectionPointId, Pt)> =
        shown.iter().filter(|(k, _, _)| level(k) == lowest).map(|(_, t, p)| (*t, placement.apply(*p))).collect();
    if clamps.len() < 2 {
        return crate::connectors::plan_land_in(doc, ids, on, first, edits);
    }
    let route = doc.routes().get(&on.route);
    let (before, after) = (route.and_then(|r| r.points.get(on.segment)).copied(), route.and_then(|r| r.points.get(on.segment + 1)).copied());
    let c = placement.origin;
    let facing = |toward: Option<Pt>, not: Option<ConnectionPointId>| {
        let q = toward?;
        let dot = |p: Pt| (p.x - c.x) * (q.x - c.x) + (p.y - c.y) * (q.y - c.y);
        clamps.iter().copied().filter(|x| Some(x.0) != not).max_by(|a, b| dot(a.1).total_cmp(&dot(b.1)))
    };
    match facing(before, None) {
        Some(a) => match facing(after, Some(a.0)) {
            Some(b) => crate::connectors::plan_land_ends_in(doc, ids, on, (RouteEnd::Point(a.0), a.1), (RouteEnd::Point(b.0), b.1), edits),
            None => crate::connectors::plan_land_in(doc, ids, on, first, edits),
        },
        None => crate::connectors::plan_land_in(doc, ids, on, first, edits),
    }
}

/// The level a prompt or JSON names for type `t` on strip `c`: a level name (`N`), a number, or
/// `All` (`None`: the whole terminal).
///
/// # Errors
/// A word that names no level, with the type's levels.
pub fn level_word(doc: &Document, c: Option<DeviceId>, t: &tt::BlockType, word: &str) -> Result<Option<u32>, CmdError> {
    let w = word.trim();
    if !t.multi() {
        return Ok(Some(1));
    }
    if w.eq_ignore_ascii_case("all") || w.eq_ignore_ascii_case("whole") {
        return Ok(None);
    }
    let names: Vec<String> = match c {
        Some(c) => tt::level_names(doc, c, t),
        None => t.builtin_level_names(),
    };
    if let Some(i) = names.iter().position(|n| n.eq_ignore_ascii_case(w)) {
        return Ok(u32::try_from(i + 1).ok());
    }
    if let Ok(n) = w.parse::<u32>()
        && (1..=t.count()).contains(&n)
    {
        return Ok(Some(n));
    }
    Err(CmdError::refused(format!("A {} has levels {}. Type one of them, or All for the whole terminal.", t.name.to_lowercase(), names.join(", "))))
}

// ---------------------------------------------------------------- `connection_points`

/// The terminal type a `connection_points` call names: `type`, else PE with `pe`, else
/// feed-through.
///
/// # Errors
/// No PE type (never in a correct build).
pub fn block_type(ty: Option<&'static tt::BlockType>, pe: bool) -> Result<&'static tt::BlockType, CmdError> {
    match ty {
        Some(t) => Ok(t),
        None if pe => tt::by_key(crate::symbols::StarterKey::TerminalBlockPe).ok_or(CmdError::refused("no PE type")),
        None => Ok(tt::feedthrough()),
    }
}

/// A `connection_points` call, as given.
#[derive(Debug, Clone)]
pub struct TerminalBlocksInput {
    /// The strip joined (`None`: a new strip).
    pub strip: Option<DeviceId>,
    pub ty: &'static tt::BlockType,
    /// The level word (`None`: level 1).
    pub level: Option<String>,
    /// The position for the first crossing.
    pub position: Option<String>,
    pub from: Pt,
    pub to: Pt,
}

/// What `connection_points` records: the fence and the level it placed.
#[derive(Debug, Clone)]
pub struct TerminalBlocks {
    pub fence: Fence,
    pub level: Option<u32>,
    /// The transaction's label.
    pub label: &'static str,
}

/// `connection_points`: one terminal, or one level, on each wire the line
/// `from`–`to` crosses on `page`.
///
/// # Errors
/// `from` and `to` the same point, a level word that names no level, or [`plan_fence_typed`]'s.
pub fn plan_terminal_blocks(
    ledger: &Ledger, ids: &mut IdAllocator, high: &mut TagHigh, page: PageId, style: Style, input: TerminalBlocksInput, tol: f64,
) -> Result<TerminalBlocks, CmdError> {
    if input.from.near(input.to, tol) {
        return Err(CmdError::input("`from` and `to` must differ"));
    }
    let level = match &input.level {
        Some(w) => level_word(ledger.document(), input.strip, input.ty, w)?,
        None => Some(1),
    };
    let kind = FenceKind { ty: input.ty, level, position: input.position };
    let fence = plan_fence_typed(ledger, ids, high, page, style, input.strip, kind, input.from, input.to, tol)?;
    let label = if input.ty.legacy() { "Place terminals" } else { "Place terminal level" };
    Ok(TerminalBlocks { fence, level, label })
}

/// The shown labels of `f`'s terminals once committed, and the echo of the line: the range placed, the
/// wires, positions and level, and any stored wire number
/// an out half did not keep (said, never dropped silently).
pub fn connection_points_message(doc: &Document, ty: &tt::BlockType, level: Option<u32>, f: &Fence) -> (Vec<String>, String) {
    let shown: Vec<String> = f.placed.iter().map(|(t, _, _, _)| tt::connection_point_name(doc, *t)).collect();
    let range = match shown.as_slice() {
        [one] => one.clone(),
        [a, .., b] => format!("{a}\u{2026}{b}"),
        [] => String::new(),
    };
    let n = f.placed.len();
    let wires = if n == 1 { "1 wire".to_string() } else { format!("{n} wires") };
    let message = if ty.legacy() {
        format!("Placed {}:{range} on {wires}.", f.tag)
    } else {
        let positions: Vec<&str> = f.placed.iter().map(|(_, l, _, _)| l.as_str()).collect();
        let span = match positions.as_slice() {
            [one] => format!("position {one}"),
            [a, .., b] => format!("positions {a}\u{2013}{b}"),
            [] => String::new(),
        };
        let what = match level {
            Some(l) if ty.multi() => format!(", level {}", tt::level_name(doc, f.strip, ty, l)),
            Some(_) => format!(", {}", ty.name.to_lowercase()),
            None => ", whole terminals".to_string(),
        };
        format!("Placed {}:{range} on {wires} ({span}{what}).", f.tag)
    };
    (shown, message)
}

// ---------------------------------------------------------------- Draw Bridge

/// The line of a bridge drawn on `page` from terminal `a` to `b`, each with where it is shown (`None`: a place with no
/// terminal yet, a preview's cursor).
///
/// # Semantics
/// - Where one of the two breaks the net (fuse, disconnect), the line stands off each on the side of the clamp it is on,
///   away from the terminal's other clamp, so it never runs through a fuse: above for clamp 1 and below for clamp 2 on
///   wires down the page, left and right on wires across it.
/// - From one side to the other it steps across in the gap before `b`, between the terminals.
/// - Terminals that do not break the net, or that do not stand beside each other, have a plain [`staple`].
pub fn bridge_line(doc: &Document, page: PageId, a: (Option<ConnectionPointId>, Pt), b: (Option<ConnectionPointId>, Pt)) -> Vec<Pt> {
    beside_breaks(doc, page, a, b).unwrap_or_else(|| staple(a.1, b.1))
}

/// [`bridge_line`] where one of the two terminals breaks the net and they stand beside each other.
fn beside_breaks(
    doc: &Document, page: PageId, (a, pa): (Option<ConnectionPointId>, Pt), (b, pb): (Option<ConnectionPointId>, Pt),
) -> Option<Vec<Pt>> {
    let breaks = |t: Option<ConnectionPointId>| t.is_some_and(|t| tt::type_of_connection_point(doc, t).breaks);
    if !breaks(a) && !breaks(b) {
        return None;
    }
    let strip = terminal_strips::strip_of_connection_point(doc, a.or(b)?)?;
    let drawn: Vec<_> = terminal_strips::drawn_points(doc, strip).into_iter().filter(|(_, _, p, _)| *p == page).collect();
    // The middle of the terminal's clamps.
    let middle = |t: Option<ConnectionPointId>| {
        let t = t?;
        let (rep, level) = (drawn.iter().find(|d| d.0 == t)?.1, tt::level_of(doc, t).0);
        let own: Vec<Pt> = drawn.iter().filter(|d| d.1 == rep && tt::level_of(doc, d.0).0 == level).map(|d| d.3).collect();
        let n = own.len() as f64;
        Some(Pt::new(own.iter().map(|p| p.x).sum::<f64>() / n, own.iter().map(|p| p.y).sum::<f64>() / n))
    };
    let (ma, mb) = (middle(a).unwrap_or(pa), middle(b).unwrap_or(pb));
    // The row runs along x where the clamps of the terminals that break the net are one above the other, else along y.
    let upright = |t, p: Pt, m: Pt| breaks(t).then(|| (p.y - m.y).abs() > (p.x - m.x).abs());
    let down = match (upright(a, pa, ma), upright(b, pb, mb)) {
        (Some(x), Some(y)) if x != y => return None,
        (x, y) => x.or(y)?,
    };
    // Along the row, then across it.
    let frame = |p: Pt| if down { (p.x, p.y) } else { (p.y, p.x) };
    let point = |along: f64, across: f64| if down { Pt::new(along, across) } else { Pt::new(across, along) };
    let ((xa, ya), (xb, yb)) = (frame(pa), frame(pb));
    // Beside each other: further apart along the row than across it.
    let (ca, cb) = (frame(ma), frame(mb));
    if (ca.0 - cb.0).abs() <= (ca.1 - cb.1).abs() {
        return None;
    }
    // The side of its terminal each clamp is on; a clamp at the side of its terminal takes the other's.
    let side = |y: f64, c: f64| ((y - c).abs() > 1e-6).then(|| (y - c).signum());
    let (sa, sb) = (side(ya, ca.1), side(yb, cb.1));
    let (sa, sb) = (sa.or(sb)?, sb.or(sa)?);
    let out = |y: f64, s: f64| y + s * BRIDGE_STANDOFF;
    if sa == sb {
        // Level, clear of the one that reaches further out.
        let y = if sa > 0.0 { out(ya.max(yb), sa) } else { out(ya.min(yb), sa) };
        return Some(vec![pa, point(xa, y), point(xb, y), pb]);
    }
    let (ya2, yb2) = (out(ya, sa), out(yb, sb));
    let (low, high) = (ya2.min(yb2), ya2.max(yb2));
    // The terminal next to `b` on the way from `a`.
    let next = drawn
        .iter()
        .map(|d| frame(d.3))
        .filter(|(x, y)| (low..=high).contains(y) && (x - xa) * (x - xb) < -1e-9)
        .map(|(x, _)| x)
        .min_by(|p, q| (p - xb).abs().total_cmp(&(q - xb).abs()))
        .unwrap_or(xa);
    let gap = f64::midpoint(next, xb);
    Some(vec![pa, point(xa, ya2), point(gap, ya2), point(gap, yb2), point(xb, yb2), pb])
}

/// The staple of a bridge from `a` to `b`: 4 mm towards the inside (up; left when
/// the terminals sit one above the other), then across.
fn staple(a: Pt, b: Pt) -> Vec<Pt> {
    let (dx, dy) = ((b.x - a.x).abs(), (b.y - a.y).abs());
    let (ox, oy) = if dy > dx { (-BRIDGE_STANDOFF, 0.0) } else { (0.0, BRIDGE_STANDOFF) };
    vec![a, Pt::new(a.x + ox, a.y + oy), Pt::new(b.x + ox, b.y + oy), b]
}

/// What `bridge` does.
#[derive(Debug, Clone, PartialEq)]
pub enum Bridge {
    /// A wire already joins the two: nothing to record.
    Already { conductor: WireId, same: bool, message: String },
    /// A new route between the two (a bridge when both are of one strip); the commit's rewrite
    /// makes its wire.
    Drawn { ops: Vec<Op>, label: String, route: RouteId, same: bool, message: String },
}

/// `bridge {from, to}`: a wire between two terminals shown on `page`; of one strip
/// it is a bridge ([`bridge_line`]).
///
/// # Errors
/// No such terminal, the same terminal twice, or one not on this page.
pub fn plan_bridge(
    doc: &Document, ids: &mut IdAllocator, page: PageId, style: Style, a: ConnectionPointId, b: ConnectionPointId,
) -> Result<Bridge, CmdError> {
    if !doc.connection_points().contains_key(&a) || !doc.connection_points().contains_key(&b) {
        return Err(CmdError::NotFound(Noun::TerminalBlock));
    }
    if a == b {
        return Err(CmdError::refused("Pick two different terminal blocks: a bridge is a wire from one terminal block to another."));
    }
    let (wa, wb) = (connection_point_words(doc, a), connection_point_words(doc, b));
    let (sa, sb) = (terminal_strips::strip_of_connection_point(doc, a), terminal_strips::strip_of_connection_point(doc, b));
    let same = sa.is_some() && sa == sb;
    if let Some(w) = crate::wires::routes::wire_between(doc, a, b) {
        return Ok(Bridge::Already { conductor: w, same, message: format!("{wa} and {wb} are already bridged.") });
    }
    let pos = |t: ConnectionPointId| {
        doc.representations_of(doc.connection_points().get(&t)?.owner.subject())
            .find_map(|(_, r)| (r.page == page).then(|| ecad_model::connectivity::derive::connection_point_position(doc, page, t)).flatten())
    };
    let (Some(pa), Some(pb)) = (pos(a), pos(b)) else {
        return Err(CmdError::refused(format!(
            "{wa} and {wb} must both be on this page to draw a bridge; open the page that shows both, or draw a wire."
        )));
    };
    let points = if same { bridge_line(doc, page, (Some(a), pa), (Some(b), pb)) } else { vec![pa, pb] };
    let (route, _, ops) = crate::wires::routes::add_route(ids, page, style, points, [RouteEnd::Point(a), RouteEnd::Point(b)]);
    let label_b = tt::connection_point_name(doc, b);
    let label = if same { format!("Bridge {wa}\u{2013}{label_b}") } else { "Wire".to_string() };
    let message = if same {
        format!("Bridged {wa}\u{2013}{label_b}.")
    } else {
        format!("{wa} and {wb} are on different strips; drawn as a wire, not a bridge.")
    };
    Ok(Bridge::Drawn { ops, label, route, same, message })
}

// ---------------------------------------------------------------- the terminal plan

/// One page of the terminal plan: for each strip shown (by index), its rows `first..end`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanPage {
    pub parts: Vec<(usize, usize, usize)>,
    /// Rows of every strip shown.
    pub total: usize,
    /// The `after` of the next page, when there is one.
    pub next: Option<usize>,
}

/// `stripplan`'s paging: strips of `lens` rows each, in order; `after` rows are
/// skipped and at most `limit` (at least 1) shown, a strip split across pages starting part-way.
pub fn plan_page(lens: &[usize], after: usize, limit: usize) -> PlanPage {
    let total: usize = lens.iter().sum();
    let mut parts = Vec::new();
    let (mut skip, mut left) = (after, limit);
    for (i, n) in lens.iter().copied().enumerate() {
        if skip >= n && n > 0 {
            skip -= n;
            continue;
        }
        if left == 0 {
            break;
        }
        let end = (skip + left).min(n);
        parts.push((i, skip, end));
        left -= end.saturating_sub(skip);
        skip = 0;
    }
    let shown_rows = limit - left;
    let next = (after.saturating_add(shown_rows) < total).then(|| after + shown_rows);
    PlanPage { parts, total, next }
}

/// The terminal plan's fields: the row model the terminal manager's table and the strip pages draw. Each is
/// `(group, key, editable, the command that writes it)`; the groups mirror the strip: inside, strip, outside, and
/// either for the row's place.
pub(crate) const PLAN_FIELDS: &[(FieldGroup, &str, bool, Option<&str>)] = &[
    (FieldGroup::Clamps, "clamps[][].target", false, None),
    (FieldGroup::Clamps, "clamps[][].wire_number", false, None),
    (FieldGroup::Clamps, "clamps[][].cable", false, None),
    (FieldGroup::Clamps, "clamps[][].core", false, None),
    (FieldGroup::Clamps, "clamps[][].wire", false, None),
    (FieldGroup::Strip, "position", true, Some("terminalblocklabel {position}")),
    (FieldGroup::Strip, "level", false, None),
    (FieldGroup::Strip, "level_name", false, None),
    (FieldGroup::Strip, "label", true, Some("terminalblocklabel {text}")),
    (FieldGroup::Strip, "type", false, None),
    (FieldGroup::Strip, "type_name", false, None),
    (FieldGroup::Strip, "state", false, None),
    (FieldGroup::Strip, "rating", true, Some("setprop rating.<position>")),
    (FieldGroup::Strip, "jumper_bars", true, Some("jumper")),
    (FieldGroup::Strip, "internal_bridge", false, None),
    (FieldGroup::Strip, "breaks", false, None),
    (FieldGroup::Strip, "bridge_group", false, None),
    (FieldGroup::Strip, "bridges", false, None),
    (FieldGroup::Strip, "marker", true, Some("accessory")),
    (FieldGroup::Either, "place", false, None),
    (FieldGroup::Either, "connection_point", false, None),
    (FieldGroup::Either, "points", false, None),
];
