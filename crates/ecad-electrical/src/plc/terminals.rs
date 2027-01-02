//! A slot's terminals as its part has them ([`SlotTerminals`]): which it has, what its points are labelled by them, and
//! the rows a person pastes.
//!
//! # Semantics
//! - A slot has the terminals set on it, else those the project keeps for its Manufacturer Part No ([`of`]). With neither
//!   its pins are counted from the channel numbers ([`crate::plc::channels::pins_for`]) and nothing here says otherwise.
//! - The label of a drawn point is stored on it, as any pin is. [`follow`], a pass of every edit, labels the points of the
//!   slots whose terminals the edit changed: by the new terminals, and by counting where they no longer say.
//! - Channels are written by the numbers the slot shows ([`read_rows`], [`rows_text`]) and stored from 0.
//! - A terminal that is no channel's point (a supply, a common, a shield) is a point of its own on the slot's edge
//!   ([`own`]). One of a single channel stands after that channel's points; one of several channels, or of none, is drawn
//!   once in the project, last in the group of the channels it serves ([`place_with`]) or where a person puts it.
//! - Until it is drawn it is written in its channels' cells, and where it is drawn on another page the cells name that
//!   place ([`elsewhere`]).
//! - A common is the return of its channels ([`return_of`]), but for a relay's, which feeds them.

use std::collections::{BTreeMap, BTreeSet};

use ecad_model::objects::slot_terminals::{GroupName, SlotTerminal, SlotTerminals, SupplyGroup, TerminalName, TerminalRole};
use ecad_model::{
    ChannelRole, ConnectionPoint, ConnectionPointId, Device, DeviceId, DeviceType, Document, IdAllocator, Op, PageId, Placement, PointKey, Pt, Style,
    StyleCatalogue, Subject, Word,
};

use crate::CmdError;
use crate::checks::{Fill, Sentence};
use crate::plc::draw::Stand;
use crate::plc::points::wiring_of;

ecad_model::word_enum! {
    /// Where the terminals a slot shows come from.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
    pub enum Source {
        /// Counted from the channel numbers.
        #[default]
        Counted,
        /// Set on the slot.
        Slot,
        /// Its part's, by Manufacturer Part No.
        Part,
    }
}

impl Source {
    /// As a list and the slot's properties say it.
    pub fn label(self) -> &'static str {
        match self {
            Source::Counted => "Counted",
            Source::Slot => "Set on the slot",
            Source::Part => "From its part",
        }
    }
}

/// The terminals of device `d`, a slot, and where they come from.
fn of_device<'a>(doc: &'a Document, d: &'a Device) -> Option<(&'a SlotTerminals, Source)> {
    let DeviceType::PlcSlot(m) = &d.device_type else { return None };
    if let Some(own) = &m.terminals {
        return Some((own, Source::Slot));
    }
    let main = d.main.as_deref()?;
    let part = doc.plc_part(main.manufacturer_part_no()?, main.manufacturer())?;
    part.terminals.as_ref().map(|t| (t, Source::Part))
}

/// The terminals of slot `c` and where they come from; `None` when they are counted.
pub fn of(doc: &Document, c: DeviceId) -> Option<(&SlotTerminals, Source)> {
    of_device(doc, doc.devices().get(&c)?)
}

/// Where the terminals slot `c` shows come from.
pub fn source(doc: &Document, c: DeviceId) -> Source {
    of(doc, c).map_or(Source::Counted, |(_, s)| s)
}

/// The printed text `t` gives point `role` of channel `i` of slot `c`.
fn name_at<'a>(doc: &Document, c: DeviceId, t: &'a SlotTerminals, i: u32, role: ChannelRole) -> Option<&'a TerminalName> {
    let first = wiring_of(doc, c, i).and_then(|w| w.points(doc).first().copied());
    t.at_point(i, role, first).map(|x| &x.name)
}

/// The printed text of point `role` of channel `i` of slot `c`; `None` where it is counted.
pub fn pin(doc: &Document, c: DeviceId, i: u32, role: ChannelRole) -> Option<String> {
    name_at(doc, c, of(doc, c)?.0, i, role).map(ToString::to_string)
}

/// The printed texts of channel `i`'s points, drawn or not, in the order its symbol draws them.
pub(crate) fn pins(doc: &Document, c: DeviceId, i: u32) -> Vec<(ChannelRole, String)> {
    let roles = wiring_of(doc, c, i).map(|w| w.points(doc)).unwrap_or_default();
    roles.iter().filter_map(|r| Some((*r, pin(doc, c, i, *r)?))).collect()
}

/// The terminals of channel `i` that no point of its symbol is, and the supplies of its group: what each is for, and its
/// printed text.
pub fn beside(doc: &Document, c: DeviceId, i: u32) -> Vec<(TerminalRole, String)> {
    let Some((t, _)) = of(doc, c) else { return Vec::new() };
    let roles = wiring_of(doc, c, i).map(|w| w.points(doc)).unwrap_or_default();
    let drawn: BTreeSet<&TerminalName> = roles.iter().filter_map(|r| name_at(doc, c, t, i, *r)).collect();
    let own = t.of_channel(i).filter(|x| !drawn.contains(&x.name)).map(|x| (x.role, x.name.to_string()));
    let supplies = t.group_of(i).into_iter().flat_map(|g| g.terminals.iter()).map(|n| (TerminalRole::SupplyIn, n.to_string()));
    own.chain(supplies).collect()
}

/// What a terminal is for, in words.
pub fn role_words(role: TerminalRole) -> &'static str {
    match role {
        TerminalRole::Signal => "signal",
        TerminalRole::SupplyOut => "supply out",
        TerminalRole::Common => "common",
        TerminalRole::Shield => "shield",
        TerminalRole::SupplyIn => "supply in",
    }
}

/// `2 supply out`, `9 common`: the terminals of [`beside`] in words; those of one role together (`1, 5 supply in`).
pub(crate) fn beside_words(terminals: &[(TerminalRole, String)]) -> Vec<Sentence> {
    let mut by_role: Vec<(TerminalRole, Vec<&str>)> = Vec::new();
    for (role, name) in terminals {
        match by_role.iter_mut().find(|(r, _)| r == role) {
            Some((_, names)) => names.push(name),
            None => by_role.push((*role, vec![name])),
        }
    }
    let words = |(role, names): (TerminalRole, Vec<&str>)| {
        Sentence::new("{names} {role}").with("names", names.join(", ")).with("role", Fill::Word(role_words(role)))
    };
    by_role.into_iter().map(words).collect()
}

/// The labels of the supply terminals that feed channel `i` of slot `c`; `None` when nobody says which do.
fn fed_by(doc: &Document, c: DeviceId, i: u32) -> Option<&[TerminalName]> {
    of(doc, c)?.0.group_of(i).map(|g| g.terminals.as_slice())
}

// ---------------------------------------------------------------- points of their own

/// The terminals of slot `c` that are no channel's point, in the part's order, each with the channels it serves.
pub fn own(doc: &Document, c: DeviceId) -> Vec<(&SlotTerminal, &[u16])> {
    let Some((t, _)) = of(doc, c) else { return Vec::new() };
    let at_channel = |x: &SlotTerminal| match (x.point, x.channels.first()) {
        (Some(p), Some(i)) => wiring_of(doc, c, u32::from(*i)).is_some_and(|w| w.points(doc).contains(&p)),
        _ => x.role == TerminalRole::Signal,
    };
    t.terminals().iter().filter(|x| !at_channel(x)).map(|x| (x, t.served(x))).collect()
}

/// The terminals of [`own`] that slot `c` has no point for yet.
pub fn not_drawn(doc: &Document, c: DeviceId) -> Vec<(&SlotTerminal, &[u16])> {
    let drawn = crate::devices::placing::labels_of(doc, c);
    own(doc, c).into_iter().filter(|(x, _)| !drawn.contains(x.name.as_str())).collect()
}

/// The first slot of the project with terminals left to draw ([`not_drawn`]).
pub(crate) fn slot_to_draw(doc: &Document) -> Option<DeviceId> {
    doc.devices().keys().copied().find(|c| !not_drawn(doc, *c).is_empty())
}

/// The terminal `name` of slot `c`, not drawn yet.
///
/// # Errors
/// No such terminal, a channel's point, or one drawn already.
pub(crate) fn undrawn<'a>(doc: &'a Document, c: DeviceId, name: &str) -> Result<&'a SlotTerminal, CmdError> {
    let who = || crate::devices::tags::tag_words(doc, c);
    let name = name.trim();
    if let Some((x, _)) = not_drawn(doc, c).into_iter().find(|(x, _)| x.name.as_str() == name) {
        return Ok(x);
    }
    Err(CmdError::refused(if own(doc, c).iter().any(|(x, _)| x.name.as_str() == name) {
        format!("{} terminal {name} is drawn already: one terminal is one point.", who())
    } else {
        format!("{} has no supply, common or shield terminal {name}.", who())
    }))
}

/// The next terminal of slot `c` to draw.
///
/// # Errors
/// All are drawn, or the slot has none.
pub(crate) fn next(doc: &Document, c: DeviceId) -> Result<String, CmdError> {
    not_drawn(doc, c).first().map(|(x, _)| x.name.to_string()).ok_or_else(|| {
        let who = crate::devices::tags::tag_words(doc, c);
        CmdError::refused(format!("{who} has no supply, common or shield terminal left to draw."))
    })
}

/// How many terminals stand after channel `i`'s points: those that serve it alone.
pub(crate) fn beside_channel(doc: &Document, c: DeviceId, i: u32) -> usize {
    own(doc, c).iter().filter(|(_, served)| matches!(served, [one] if u32::from(*one) == i)).count()
}

/// How far a channel of slot `c` drawn by cell `s` reaches along the slot's edge, mm: its cell, or its points and the
/// terminals that serve it alone, a point's pitch each.
pub(crate) fn channel_width(doc: &Document, c: DeviceId, i: u32, s: &crate::symbols::Starter) -> f64 {
    let points = crate::plc::channels::roles_of(s).len().saturating_add(beside_channel(doc, c, i));
    s.size().0.max(points as f64 * crate::plc::points::POINT_PITCH)
}

/// How many terminals several channels share stand after each of `channels` of slot `c`, about to be drawn: those not drawn
/// yet, after the last channel each serves.
pub(crate) fn shared_after(doc: &Document, c: DeviceId, channels: &[u32]) -> BTreeMap<u32, usize> {
    let mut out = BTreeMap::new();
    for (_, served) in not_drawn(doc, c).iter().filter(|(x, served)| served.len() > 1 && x.role != TerminalRole::SupplyIn) {
        if let Some(i) = served.iter().map(|i| u32::from(*i)).filter(|i| channels.contains(i)).max() {
            *out.entry(i).or_default() += 1;
        }
    }
    out
}

/// A channel just drawn: its index, its first and last points across the page, and how its cell stands.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Drawn {
    pub index: u32,
    pub first: Pt,
    pub last: Pt,
    pub stand: Stand,
}

impl Drawn {
    /// Channel `index` drawn by cell `s` at `pl`.
    pub(crate) fn of(index: u32, s: &crate::symbols::Starter, pl: &Placement) -> Option<Drawn> {
        let points = || s.definition().ok().into_iter().flat_map(|d| d.connection_points.iter().map(|td| pl.apply(td.at)));
        let across = |a: &Pt, b: &Pt| a.x.total_cmp(&b.x);
        Some(Drawn { index, first: points().min_by(across)?, last: points().max_by(across)?, stand: Stand::of(pl) })
    }
}

/// Draw the terminals of slot `c` that go with the channels `cells` just planned on `page`, all on one line: those of one
/// channel after its points, then with `shared`, once every channel of the slot is drawn, the others after the last. `free`
/// says whether a point may go at a place; one with no room stays to be placed. Appends to `ops` and gives the points made.
#[allow(clippy::too_many_arguments)]
pub(crate) fn place_with(
    doc: &Document, ids: &mut IdAllocator, page: PageId, style: &Style, c: DeviceId, cells: &[Drawn], shared: bool, free: impl Fn(Pt) -> bool,
    ops: &mut Vec<Op>,
) -> Result<Vec<(ConnectionPointId, Pt)>, CmdError> {
    let drawn = crate::plc::channels::points(doc, c);
    let is_drawn = |i: u32| drawn.contains_key(&i) || cells.iter().any(|x| x.index == i) || wiring_of(doc, c, i).is_none();
    let whole = shared && (0..crate::plc::node::channel_count(doc, c)).all(is_drawn);
    let at = places(&not_drawn(doc, c), cells, whole, free);
    if at.is_empty() {
        return Ok(Vec::new());
    }
    let def = definition(doc, ids, ops)?;
    at.into_iter().map(|(x, q, stand)| Ok((plan(ids, page, style, def, c, x, q, (stand, crate::symbols::drawn_scale(doc)), ops)?, q))).collect()
}

/// A terminal with the place of its point and how it stands.
pub(crate) type Placed<'a> = (&'a SlotTerminal, Pt, Stand);

/// Where the terminals `left` go with the channels `cells`: one of a single channel a point's pitch after its last point,
/// short of the next channel; with `shared` the others too, one that serves channels here after the last of those where there
/// is room before the next, else after them all. Only at places that are `free`.
pub(crate) fn places<'a>(left: &[(&'a SlotTerminal, &'a [u16])], cells: &[Drawn], shared: bool, free: impl Fn(Pt) -> bool) -> Vec<Placed<'a>> {
    let line = |p: Pt| p.y.round() as i64;
    let on_last_line = |x: &&Drawn| cells.last().is_some_and(|l| line(l.last) == line(x.last));
    let Some(end) = cells.iter().filter(on_last_line).max_by(|a, b| a.last.x.total_cmp(&b.last.x)) else { return Vec::new() };
    let pitch = crate::plc::points::POINT_PITCH;
    let mut at: Vec<Placed<'a>> = Vec::new();
    // The place of the next terminal of each channel, and after them all.
    let mut after: BTreeMap<u32, (Pt, Stand)> = cells.iter().map(|x| (x.index, (x.last, x.stand))).collect();
    let mut last = end.last;
    // The channels' first points along each line: a terminal stands short of the next one's.
    let mut firsts: BTreeMap<i64, Vec<f64>> = BTreeMap::new();
    for x in cells {
        firsts.entry(line(x.first)).or_default().push(x.first.x);
    }
    firsts.values_mut().for_each(|v| v.sort_by(f64::total_cmp));
    let before_next = |q: Pt| {
        let on = firsts.get(&line(q)).map(Vec::as_slice).unwrap_or_default();
        on.get(on.partition_point(|x| *x < q.x - pitch + 0.5)).is_none_or(|next| next - q.x > pitch - 0.5)
    };
    for (x, served) in left {
        if let [one] = served
            && let Some((p, stand)) = after.get_mut(&u32::from(*one))
        {
            let q = Pt::new(p.x + pitch, p.y);
            if before_next(q) && free(q) {
                *p = q;
                at.push((x, q, *stand));
                last = if line(q) == line(last) && q.x > last.x { q } else { last };
            }
        }
    }
    for (x, served) in left.iter().filter(|_| shared) {
        if matches!(served, [one] if after.contains_key(&u32::from(*one))) {
            continue;
        }
        // Last in the group of the channels it serves.
        let serves = || served.iter().map(|i| u32::from(*i)).filter(|i| after.contains_key(i));
        if x.role != TerminalRole::SupplyIn
            && let Some((p, stand)) = serves().max().and_then(|i| after.get_mut(&i))
        {
            let q = Pt::new(p.x + pitch, p.y);
            if line(q) == line(last) && q.x <= last.x && before_next(q) && free(q) {
                *p = q;
                at.push((x, q, *stand));
                continue;
            }
        }
        let q = Pt::new(last.x + pitch, last.y);
        if free(q) {
            last = q;
            at.push((x, q, end.stand));
        }
    }
    at
}

/// The channels of slot `c` drawn on `page`.
pub(crate) fn cells_on(doc: &Document, c: DeviceId, page: PageId) -> Vec<Drawn> {
    let cell = |r: &ecad_model::Representation| {
        let (i, _) = r.connection_points.keys().find_map(|t| crate::plc::channels::point_of(doc, *t))?;
        let (d, pl) = crate::devices::tags::rep_definition(doc, r)?;
        Drawn::of(i, crate::symbols::catalogue::of_definition(d)?, &pl)
    };
    doc.representations_of(Subject::Device(c)).filter(|(_, r)| r.page == page).filter_map(|(_, r)| cell(r)).collect()
}

/// The slot terminal's symbol in the project, embedded by `ops` where it is not there yet.
pub(crate) fn definition(doc: &Document, ids: &mut IdAllocator, ops: &mut Vec<Op>) -> Result<ecad_model::DefinitionId, CmdError> {
    let s = crate::symbols::catalogue::starter(crate::symbols::StarterKey::Chterm);
    let own = s.definition()?;
    let embedded = ops.iter().find_map(|op| match op {
        Op::EmbedDefinition { id, definition } if definition == own => Some(*id),
        _ => None,
    });
    if let Some(d) = embedded {
        return Ok(d);
    }
    crate::symbols::catalogue::definition_for(doc, ids, s, ops)
}

/// Draw terminal `x` of slot `c` with its point at `at`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn plan(
    ids: &mut IdAllocator, page: PageId, style: &Style, definition: ecad_model::DefinitionId, c: DeviceId, x: &SlotTerminal, at: Pt,
    (stand, scale): (Stand, f64), ops: &mut Vec<Op>,
) -> Result<ConnectionPointId, CmdError> {
    use ecad_model::{Form, Item, ItemId, ItemKind, Representation, RepresentationId, SymbolInstance};
    let s = crate::symbols::catalogue::starter(crate::symbols::StarterKey::Chterm);
    let local = s.definition()?.connection_points.first().map(|td| td.at).unwrap_or(Pt::new(0.0, 0.0));
    let placement = stand.place(local, at, scale);
    let (id, item, rep): (ConnectionPointId, ItemId, RepresentationId) = (ids.fresh(), ids.fresh(), ids.fresh());
    ops.push(Op::AddConnectionPoint {
        id,
        connection_point: ConnectionPoint {
            owner: c.into(),
            label: Some(crate::devices::point_label(x.name.as_str())?),
            key: Some(PointKey::Slot(x.role)),
            accepts: Default::default(),
            polarity: x.role.polarity(),
            protective_earth: false,
            not_used: false,
            heading: None,
            seat: None,
            test_pulse: None,
            role: None,
        },
    });
    ops.push(Op::AddItem { id: item, item: Item::new(page, style.clone(), ItemKind::Symbol(SymbolInstance { definition, placement })) });
    ops.push(Op::LinkRepresentation {
        id: rep,
        rep: Representation {
            texts: Default::default(),
            description: None,
            subject: Subject::Device(c),
            page,
            form: Form::Symbol,
            role: ecad_model::Role::Part(s.part_role()),
            items: vec![item],
            connection_points: BTreeMap::from([(id, local)]),
            locked: false,
            draws: Default::default(),
        },
    });
    Ok(id)
}

/// Whether nothing is in the way of a new point at `at` on `page`: no wire runs through it, and no symbol's point is
/// nearer than a point's pitch.
pub(crate) fn is_free(doc: &Document, page: PageId) -> impl Fn(Pt) -> bool + '_ {
    let points: Vec<Pt> = ecad_model::connectivity::derive::connection_point_positions(doc, page).into_iter().map(|(_, _, p)| p).collect();
    let near = crate::plc::points::POINT_PITCH - 0.5;
    move |at| {
        points.iter().all(|p| !((p.x - at.x).abs() < near && (p.y - at.y).abs() < near))
            && crate::wires::placing::landing_point(doc, page, at).is_none()
    }
}

/// The channels `served` by the numbers slot `c` shows: `0-3`.
pub(crate) fn served_words(doc: &Document, c: DeviceId, served: &[u16]) -> String {
    channels_text(served, crate::plc::channels::first_number(doc, c))
}

/// The terminal at point `t` of slot `c`, by its printed text, and the channels it serves.
fn at_point(doc: &Document, c: DeviceId, t: ConnectionPointId) -> Option<(&SlotTerminal, &[u16])> {
    let point = doc.connection_points().get(&t).filter(|x| x.key.as_ref().is_some_and(|k| k.slot().is_some()))?;
    let (terminals, _) = of(doc, c)?;
    let x = terminals.terminals().iter().find(|x| point.label.as_deref() == Some(x.name.as_str()))?;
    Some((x, terminals.served(x)))
}

/// The channels the terminal at point `t` of slot `c` serves.
pub fn serving(doc: &Document, c: DeviceId, t: ConnectionPointId) -> Option<&[u16]> {
    at_point(doc, c, t).map(|(_, served)| served)
}

/// The labels of the supply terminals that feed what point `t` of slot `c` gives out: a channel's, or a supply out's.
pub(crate) fn feeding(doc: &Document, c: DeviceId, t: ConnectionPointId) -> Option<&[TerminalName]> {
    let i = match crate::plc::channels::point_of(doc, t) {
        Some((i, _)) => i,
        None => u32::from(*at_point(doc, c, t)?.1.first()?),
    };
    fed_by(doc, c, i)
}

/// Whether channel `i` of slot `c` is a relay output.
pub(crate) fn is_relay(doc: &Document, c: DeviceId, i: u16) -> bool {
    use ecad_model::objects::plc::{DigitalSignal, Signal};
    let signal = crate::plc::edit::slot_of(doc, c).and_then(|m| m.signal_of(u32::from(i)));
    matches!(signal, Some(Signal::DigitalOut(DigitalSignal::Relay)))
}

/// The points of slot `c` at the other side of the relay contacts point `t` is on: the outputs of a common, or the common of
/// an output. None where its terminals do not say.
pub fn relay_contacts(doc: &Document, c: DeviceId, t: ConnectionPointId) -> Vec<ConnectionPointId> {
    let output = |x: ConnectionPointId| crate::plc::channels::point_of(doc, x).filter(|(_, role)| *role == ChannelRole::Out);
    let points = || doc.connection_points_of(c);
    if let Some((i, _)) = output(t) {
        let Some(i) = u16::try_from(i).ok().filter(|i| is_relay(doc, c, *i)) else { return Vec::new() };
        let Some((terminals, _)) = of(doc, c) else { return Vec::new() };
        let commons = || terminals.of_channel(u32::from(i)).filter(|x| x.role == TerminalRole::Common);
        let is_common = |x: &ConnectionPoint| {
            x.key.as_ref().and_then(PointKey::slot) == Some(TerminalRole::Common) && commons().any(|n| x.label.as_deref() == Some(n.name.as_str()))
        };
        return points().filter(|(_, x)| is_common(x)).map(|(x, _)| x).collect();
    }
    let Some((_, served)) = at_point(doc, c, t).filter(|(x, _)| x.role == TerminalRole::Common) else { return Vec::new() };
    let outputs: BTreeSet<u32> = served.iter().filter(|i| is_relay(doc, c, **i)).map(|i| u32::from(*i)).collect();
    points().filter(|(x, _)| output(*x).is_some_and(|(i, _)| outputs.contains(&i))).map(|(x, _)| x).collect()
}

/// The points of slot `c`'s relay contacts: its commons that feed outputs, and those outputs.
pub(crate) fn relay_points(doc: &Document, c: DeviceId) -> BTreeSet<ConnectionPointId> {
    let is_common = |x: &ConnectionPoint| x.key.as_ref().and_then(PointKey::slot) == Some(TerminalRole::Common);
    let mut out = BTreeSet::new();
    for (t, _) in doc.connection_points_of(c).filter(|(_, x)| is_common(x)) {
        let outputs = relay_contacts(doc, c, t);
        if !outputs.is_empty() {
            out.insert(t);
            out.extend(outputs);
        }
    }
    out
}

/// Whether point `t` is a common that is the return of its channels: any but a relay output's, which feeds them.
pub fn return_of(doc: &Document, t: ConnectionPointId) -> bool {
    let Some(x) = doc.connection_points().get(&t) else { return false };
    if x.key.as_ref().and_then(PointKey::slot) != Some(TerminalRole::Common) {
        return false;
    }
    let Some(c) = x.device() else { return false };
    !at_point(doc, c, t).is_some_and(|(_, served)| served.iter().any(|i| is_relay(doc, c, *i)))
}

/// The pages that say where representation `r` of a slot is: the slot's own, and those of the slots the rail feeds from it.
pub(crate) fn pages_naming(doc: &Document, r: &ecad_model::Representation) -> Vec<PageId> {
    let Subject::Device(c) = r.subject else { return Vec::new() };
    if crate::plc::edit::slot_of(doc, c).is_none() {
        return Vec::new();
    }
    let own = doc.representations_of(Subject::Device(c)).map(|(_, r)| r.page);
    own.chain(crate::plc::rail::pages_fed_from(doc, c)).collect()
}

// ---------------------------------------------------------------- rows

/// Most characters of a pasted table.
const MAX_ROWS_TEXT: usize = 200_000;

/// The terminals `text` says, a line each, on a slot whose first channel is number `first`: the printed text, the role
/// (`signal` when left out), the channels (`1`, `0-3`, `1, 5`), the supply group and the point of the symbol, with a tab or
/// a semicolon between them. A single column is each channel's signal terminal, in channel order.
///
/// # Errors
/// The first line that does not read, by its number, or what [`SlotTerminals::new`] refuses.
pub fn read_rows(text: &str, first: u32) -> Result<SlotTerminals, CmdError> {
    if text.len() > MAX_ROWS_TEXT {
        return Err(CmdError::refused("That is more text than the terminals of one slot."));
    }
    let lines = text.lines().enumerate().map(|(n, l)| (n.saturating_add(1), l)).filter(|(_, l)| !l.trim().is_empty());
    let cells = |l: &str| -> Vec<String> { l.split(['\t', ';']).map(|c| c.trim().to_string()).collect() };
    let heading = |c: &[String]| c.first().is_some_and(|c| c.eq_ignore_ascii_case("terminal"));
    let rows: Vec<(usize, Vec<String>)> = lines.map(|(n, l)| (n, cells(l))).filter(|(_, c)| !heading(c)).collect();
    let single = rows.iter().all(|(_, c)| c.iter().skip(1).all(String::is_empty));
    let mut terminals = Vec::new();
    let mut groups: Vec<(GroupName, Vec<TerminalName>, BTreeSet<u16>)> = Vec::new();
    for (k, (n, row)) in rows.iter().enumerate() {
        let bad = |why: String| CmdError::refused(format!("Line {n}: {why}."));
        let cell = |i: usize| row.get(i).map(String::as_str).filter(|c| !c.is_empty());
        let name = TerminalName::new(cell(0).unwrap_or_default()).map_err(|e| bad(format!("the terminal: {e}")))?;
        let role = match cell(1) {
            None => TerminalRole::Signal,
            Some(w) => TerminalRole::parse(&w.replace(' ', "_")).ok_or_else(|| {
                let roles: Vec<&str> = TerminalRole::ALL.iter().map(|r| role_words(*r)).collect();
                bad(format!("{w} is not what a terminal is for: {}", roles.join(", ")))
            })?,
        };
        let channels = if single {
            vec![u16::try_from(k).unwrap_or(u16::MAX)]
        } else {
            read_channels(cell(2).unwrap_or_default(), first).map_err(|e| bad(e.to_string()))?
        };
        let point = cell(4).map(|w| ChannelRole::parse(w).ok_or_else(|| bad(format!("{w} is not a point of a channel's symbol")))).transpose()?;
        if let Some(g) = cell(3) {
            let g = GroupName::new(g).map_err(|e| bad(format!("the supply group: {e}")))?;
            let at = groups.iter().position(|x| x.0 == g).unwrap_or(groups.len());
            if at == groups.len() {
                groups.push((g, Vec::new(), BTreeSet::new()));
            }
            if let Some(x) = groups.get_mut(at) {
                x.2.extend(channels.iter().copied());
                if role == TerminalRole::SupplyIn {
                    x.1.push(name.clone());
                }
            }
        } else if role == TerminalRole::SupplyIn && !channels.is_empty() {
            return Err(bad(format!("{name} is a supply in: name its supply group")));
        }
        let channels = if role == TerminalRole::SupplyIn { Vec::new() } else { channels };
        terminals.push(SlotTerminal { name, role, channels, point });
    }
    let groups = groups.into_iter().map(|(name, terminals, channels)| SupplyGroup { name, terminals, channels: channels.into_iter().collect() });
    SlotTerminals::new(terminals, groups.collect()).map_err(refused)
}

/// A refusal of terminals that are not well formed.
fn refused(e: ecad_model::objects::slot_terminals::TerminalsError) -> CmdError {
    CmdError::refused(format!("The terminals are refused: {e}."))
}

/// Why a cell of channels does not read.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
enum WrongChannel {
    #[error("{0:?} is not a channel number")]
    NotANumber(String),
    #[error("the channels start at {0}")]
    Before(u32),
    #[error("a slot has no channel {0}")]
    Beyond(u32),
}

/// The channels `text` names by the numbers shown: `1`, `0-3`, `1, 5`.
fn read_channels(text: &str, first: u32) -> Result<Vec<u16>, WrongChannel> {
    let index = |t: &str| {
        let n: u32 = t.trim().parse().map_err(|_| WrongChannel::NotANumber(t.trim().to_string()))?;
        let i = n.checked_sub(first).ok_or(WrongChannel::Before(first))?;
        u16::try_from(i).ok().filter(|i| *i < ecad_model::objects::plc::MAX_CHANNELS).ok_or(WrongChannel::Beyond(n))
    };
    let mut out = Vec::new();
    for part in text.split(',').map(str::trim).filter(|p| !p.is_empty()) {
        match part.split_once(['-', '–']) {
            Some((a, b)) => out.extend(index(a)?..=index(b)?),
            None => out.push(index(part)?),
        }
    }
    Ok(out)
}

/// `channels` as [`read_channels`] reads them: `0-3, 5`.
fn channels_text(channels: &[u16], first: u32) -> String {
    let mut runs: Vec<(u32, u32)> = Vec::new();
    for c in channels.iter().map(|c| u32::from(*c).saturating_add(first)) {
        match runs.last_mut() {
            Some((_, b)) if b.saturating_add(1) == c => *b = c,
            _ => runs.push((c, c)),
        }
    }
    runs.into_iter().map(|(a, b)| if a == b { a.to_string() } else { format!("{a}-{b}") }).collect::<Vec<_>>().join(", ")
}

/// `t` as [`read_rows`] reads it back, tabs between the columns.
pub fn rows_text(t: &SlotTerminals, first: u32) -> String {
    let mut out = String::new();
    for x in t.terminals() {
        let group = match x.role {
            TerminalRole::SupplyIn => t.supply_groups().iter().find(|g| g.terminals.contains(&x.name)),
            _ => None,
        };
        let channels = group.map_or(x.channels.as_slice(), |g| &g.channels);
        let cells = [
            x.name.to_string(),
            role_words(x.role).to_string(),
            channels_text(channels, first),
            group.map(|g| g.name.to_string()).unwrap_or_default(),
            x.point.map(|p| p.word().to_string()).unwrap_or_default(),
        ];
        out.push_str(cells.join("\t").trim_end());
        out.push('\n');
    }
    out
}

// ---------------------------------------------------------------- the pass

/// The ops labelling the points of each slot whose terminals `ops` changed, on the document after them.
pub(crate) fn follow(doc: &Document, ops: &[Op]) -> Vec<Op> {
    // Each slot, and the terminals it had.
    let mut changed: BTreeMap<DeviceId, Option<SlotTerminals>> = BTreeMap::new();
    let mut parts: BTreeMap<String, Option<SlotTerminals>> = BTreeMap::new();
    for op in ops {
        match op {
            Op::SetStyle { catalogue: StyleCatalogue::PlcPart, before, after, .. } => {
                for r in [before, after].into_iter().flatten() {
                    let was = before.as_ref().filter(|b| b.name == r.name).and_then(|b| b.body.plc_part()).and_then(|p| p.terminals.clone());
                    parts.entry(r.name_str().to_lowercase()).or_insert(was);
                }
            }
            Op::ModifyDevice { id, before, after } => {
                let (was, is) = (of_device(doc, before).map(|x| x.0), of_device(doc, after).map(|x| x.0));
                if was != is {
                    changed.entry(*id).or_insert_with(|| was.cloned());
                }
            }
            _ => {}
        }
    }
    if !parts.is_empty() {
        // One pass over the devices, for an edit of a part only.
        for (c, d) in doc.devices() {
            let DeviceType::PlcSlot(m) = &d.device_type else { continue };
            let part = d.main.as_deref().and_then(|p| p.manufacturer_part_no()).and_then(|n| parts.get(&n.trim().to_lowercase()));
            if let Some(was) = part.filter(|_| m.terminals.is_none()) {
                changed.entry(*c).or_insert_with(|| was.clone());
            }
        }
    }
    changed.into_iter().flat_map(|(c, was)| relabel(doc, c, was.as_ref())).collect()
}

/// The ops labelling the drawn points of slot `c`, which had the terminals `was`: by those it has, and by counting for a
/// point that `was` named and nothing names now. A pin typed by hand stays where neither says.
fn relabel(doc: &Document, c: DeviceId, was: Option<&SlotTerminals>) -> Vec<Op> {
    let now = of(doc, c).map(|x| x.0);
    let renamed = was.zip(now).map(|(was, now)| renamed(doc, c, was, now)).unwrap_or_default();
    let mut labels = crate::devices::placing::labels_of(doc, c);
    let (mut named, mut counted) = (Vec::new(), Vec::new());
    for (i, points) in crate::plc::channels::points(doc, c) {
        for (role, t, label) in points {
            let at = |s: &SlotTerminals| name_at(doc, c, s, i, role).map(ToString::to_string);
            match now.and_then(at) {
                Some(n) if n != label => {
                    labels.remove(&label);
                    named.push((t, n));
                }
                None if was.and_then(at).is_some_and(|n| n == label) => {
                    labels.remove(&label);
                    counted.push((i, role, t));
                }
                _ => {}
            }
        }
    }
    labels.extend(named.iter().map(|(_, n)| n.clone()));
    labels.extend(renamed.iter().map(|(_, x)| x.name.to_string()));
    for (i, role, t) in counted {
        named.push((t, crate::plc::channels::counted_pin(doc, c, i, role, &mut labels)));
    }
    // Every label that goes is let go before one takes its place.
    let (mut off, mut on) = (Vec::new(), Vec::new());
    for (id, name) in named {
        let (Some(point), Ok(label)) = (doc.connection_points().get(&id), crate::devices::point_label(&name)) else { continue };
        off.push(Op::RemoveConnectionPoint { id, connection_point: point.clone() });
        on.push(Op::AddConnectionPoint { id, connection_point: ConnectionPoint { label: Some(label), ..point.clone() } });
    }
    for (id, x) in renamed {
        let (Some(point), Ok(label)) = (doc.connection_points().get(&id), crate::devices::point_label(x.name.as_str())) else { continue };
        off.push(Op::RemoveConnectionPoint { id, connection_point: point.clone() });
        let (key, polarity) = (Some(PointKey::Slot(x.role)), x.role.polarity());
        on.push(Op::AddConnectionPoint { id, connection_point: ConnectionPoint { label: Some(label), key, polarity, ..point.clone() } });
    }
    off.append(&mut on);
    off
}

/// The points of slot `c`'s own terminals that are another terminal's now: the one with its text and another use, else the
/// one that is for the same and serves the same channels. A point of a terminal the slot has no more stays as it was.
fn renamed<'a>(doc: &Document, c: DeviceId, was: &SlotTerminals, now: &'a SlotTerminals) -> Vec<(ConnectionPointId, &'a SlotTerminal)> {
    let mut taken: BTreeSet<&TerminalName> = BTreeSet::new();
    let points: Vec<(ConnectionPointId, &str, TerminalRole)> =
        doc.connection_points_of(c).filter_map(|(t, x)| Some((t, x.label.as_deref()?, x.key.as_ref()?.slot()?))).collect();
    let mut out = Vec::new();
    let mut moved = Vec::new();
    for (t, label, role) in points {
        match now.terminals().iter().find(|x| x.name.as_str() == label) {
            Some(x) => {
                taken.insert(&x.name);
                if x.role != role && x.role != TerminalRole::Signal {
                    out.push((t, x));
                }
            }
            None => moved.push((t, label)),
        }
    }
    for (t, label) in moved {
        let Some(old) = was.terminals().iter().find(|x| x.name.as_str() == label) else { continue };
        let same = |x: &&SlotTerminal| x.role == old.role && now.served(x) == was.served(old) && !taken.contains(&x.name);
        if let Some(x) = now.terminals().iter().find(same) {
            taken.insert(&x.name);
            out.push((t, x));
        }
    }
    out
}
