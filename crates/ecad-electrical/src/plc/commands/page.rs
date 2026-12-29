//! `plcpage`: what a slot's page shows, and where on it.
//!
//! # Semantics
//! - The slot stands in the middle of the sheet, its terminals one step of the grid apart ([`POINT_PITCH`]). At least
//!   [`BESIDE_MM`] stays clear between it and the frame's sides, so how many terminals a sheet takes follows from its size
//!   and its margins.
//! - What does not fit goes to a further sheet ([`sheets`]). A sheet takes at most [`MAX_SIGNALS`] terminals of channels;
//!   a channel's own terminals stay on its sheet, and channels that share a common stay together where they fit.
//! - A common of several channels stands after the last of them. The supplies take the last places of the first sheet.
//! - Inputs stand with their terminals on the top edge and outputs on the bottom one, as the project's settings say
//!   (`plc.points.inputs`, `plc.points.outputs`); a slot of both goes by the setting for inputs.
//! - At least [`OVER_MM`] stays clear over the terminals, room for a wire's number, size and colour.

use std::collections::BTreeSet;

use ecad_model::document::book::Book;
use ecad_model::document::sheet;
use ecad_model::objects::slot_terminals::{SlotTerminal, TerminalRole};
use ecad_model::{DeviceId, Document, IdAllocator, Ledger, Op, PageId, Pt, Style, Subject};

use super::Cells;
use crate::defaults;
use crate::devices::tags::TagHigh;
use crate::error::CmdError;
use crate::plc::channels::{Join, channels_words, first_number, numbered_for, pins_for, plan_cell, points, roles_of};
use crate::plc::draw::Stand;
use crate::plc::node::{self, NodeRef, SlotKind, has_channels};
use crate::plc::points::{POINT_PITCH, wiring_of};
use crate::plc::{signals, slot_kind_of, terminals as edge};
use crate::symbols::Starter;

/// Clear between a slot and each side of the frame, mm.
const BESIDE_MM: f64 = 10.0;
/// Clear over a slot's terminals, mm.
const OVER_MM: f64 = 40.0;
/// The most terminals of channels on one sheet. Commons of several channels and supplies are not counted.
const MAX_SIGNALS: usize = 16;
/// How far up the drawing area the terminals of a slot stand on its top edge, and on its bottom edge.
const HEIGHT_UP: (f64, f64) = (0.62, 0.38);
/// The snap every place is on, mm.
const SNAP: f64 = 2.5;
/// Most characters of a page number `after` names (longer cannot be a page).
const MAX_AFTER: usize = 64;

/// `plc.page.title` filled in for `slot`: `{tag}`, `{plc_type}`, `{channels}`, `{node}`, `{slot_number}`,
/// `{slot_number:02}`.
pub fn title(doc: &Document, slot: DeviceId, ty: SlotKind) -> String {
    let pattern = ecad_model::registry::resolve(doc, &defaults::plc::PAGE_TITLE, ecad_model::registry::Scope::project()).text();
    let (node, slot_number) = match (node::node_ref(doc, slot), node::slot_number_of(doc, slot)) {
        (NodeRef::Node(r), s) => (crate::devices::tags::tag_words(doc, r), s),
        (_, s) => (String::new(), s),
    };
    // Channels of several kinds: how many of each.
    let kinds = crate::plc::edit::slot_of(doc, slot).map(|m| signals::kind_counts((0..m.channel_count()).filter_map(|i| m.signal_of(i))));
    let channels = match kinds {
        Some(k) if k.len() > 1 => signals::counts_words(&k),
        _ if has_channels(doc, slot) => node::channel_count(doc, slot).to_string(),
        _ => String::new(),
    };
    let t = pattern
        .replace("{tag}", &crate::devices::tags::tag_words(doc, slot))
        .replace("{plc_type}", &if ty.body().is_some() { ty.code().to_string() } else { node::type_name_of(doc, slot, ty) })
        .replace("{channels}", &channels)
        .replace("{node}", &node)
        .replace("{slot_number:02}", &slot_number.map(|s| format!("{s:02}")).unwrap_or_default())
        .replace("{slot_number}", &slot_number.map(|s| s.to_string()).unwrap_or_default());
    let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
    if t.is_empty() { crate::devices::tags::tag_words(doc, slot) } else { t }
}

/// Whether `c` has a slot body drawn anywhere.
fn body_drawn(doc: &Document, c: DeviceId) -> bool {
    doc.representations_of(Subject::Device(c))
        .any(|(_, r)| crate::devices::tags::rep_starter(doc, r).is_some_and(|s| SlotKind::of_symbol(s).is_some()))
}

/// What a slot's page shows.
#[derive(Debug, Clone)]
pub struct PageSlot {
    pub slot: DeviceId,
    pub ty: SlotKind,
    /// The slot's tag.
    pub tag: String,
    /// Its channel count (0 without channels).
    pub n: u32,
    /// The channel indexes not drawn yet that a cell draws.
    pub missing: Vec<u32>,
    /// Whether the body is drawn too (it is drawn nowhere yet).
    pub body: bool,
    /// Whether it has terminals of its own not drawn yet, a supply or a common.
    pub terminals: bool,
}

/// What of slot `c` is still to be drawn, if anything is.
pub fn left_of(doc: &Document, c: DeviceId) -> Option<PageSlot> {
    page_slot(doc, &c.hex()).ok()
}

/// The slot `slot` names and what its page will show.
///
/// # Errors
/// No such slot, a node, or one already drawn whole.
pub fn page_slot(doc: &Document, slot: &str) -> Result<PageSlot, CmdError> {
    let slot = crate::devices::tags::device_named(doc, slot)?;
    let tag = crate::devices::tags::tag_words(doc, slot);
    let ty = slot_kind_of(doc, slot).ok_or_else(|| {
        CmdError::refused(match crate::plc::edit::node_of(doc, slot) {
            Some(_) => format!("{tag} is a node, which has no symbol: its slots have the pages."),
            None => format!("{tag} is not a PLC slot."),
        })
    })?;
    let n = node::channel_count(doc, slot);
    let pts = points(doc, slot);
    let missing: Vec<u32> = (0..n).filter(|i| !pts.contains_key(i) && wiring_of(doc, slot, *i).is_some()).collect();
    // A part that says its supplies and commons has those, not the body's; a supply the rail brings has none.
    let own = edge::own(doc, slot);
    let says_its_supply = own.iter().any(|(_, served)| served.len() != 1) || !crate::plc::rail::feeds(doc, slot).is_empty();
    let body = !body_drawn(doc, slot) && ty.drawn_as().is_some() && !says_its_supply;
    let terminals = !edge::not_drawn(doc, slot).is_empty();
    let nothing = missing.is_empty() && !body && !terminals;
    if nothing && doc.representations_of(Subject::Device(slot)).next().is_none() {
        return Err(CmdError::refused(format!("No symbol draws {tag} ({}).", node::type_name_of(doc, slot, ty))));
    }
    if nothing {
        let pages = crate::plc::overview::pages_of(doc, slot);
        let at = pages.first().map(|p| format!(" ({})", crate::references::cables::page_number_words(doc, *p))).unwrap_or_default();
        return Err(CmdError::refused(if n > 0 { format!("All {n} channels of {tag} are drawn{at}.") } else { format!("{tag} is drawn{at}.") }));
    }
    Ok(PageSlot { slot, ty, tag, n, missing, body, terminals })
}

/// The page a slot's new page goes after: `after` (a page number as shown), else the last page on
/// which a slot of the same node is drawn, else the last drawn page.
///
/// # Errors
/// An `after` that names no page.
pub fn after_page(doc: &Document, book: &Book, slot: DeviceId, after: Option<&str>) -> Result<Option<PageId>, CmdError> {
    if let Some(n) = after {
        let n = n.trim();
        if n.is_empty() || n.chars().count() > MAX_AFTER {
            return Err(CmdError::refused("`after` is a page number such as \"107\"."));
        }
        return book
            .order
            .iter()
            .copied()
            .find(|p| book.number(doc, *p) == n)
            .map(Some)
            .ok_or_else(|| CmdError::not_found("page", format!("No page {n}.")));
    }
    // The last page on which a slot of the same node is drawn.
    let mates: Vec<DeviceId> = match node::node_ref(doc, slot) {
        NodeRef::Node(r) => doc.plc_slots(r).collect(),
        NodeRef::None | NodeRef::Missing(_) => Vec::new(),
    };
    let pages: BTreeSet<PageId> =
        mates.iter().flat_map(|c| doc.representations_of(Subject::Device(*c)).map(|(_, r)| r.page).collect::<Vec<_>>()).collect();
    if let Some(p) = book.order.iter().rev().find(|p| pages.contains(p)) {
        return Ok(Some(*p));
    }
    // Else the last page that is not generated.
    Ok(book.order.iter().rev().find(|p| crate::pages::generated::kind_of(doc, **p).is_none()).copied())
}

/// A channel or a terminal of its own, where it stands on a sheet.
#[derive(Debug, Clone, Copy)]
enum Stood<'a> {
    Channel(u32, &'static Starter),
    Terminal(&'a SlotTerminal),
}

/// What one sheet shows of a slot, left to right.
#[derive(Debug, Clone, Default)]
pub struct SlotSheet<'a> {
    row: Vec<Stood<'a>>,
    /// The channels on it, by index.
    pub channels: Vec<u32>,
    /// Whether the body is on it, after everything else.
    body: Option<&'static Starter>,
}

impl SlotSheet<'_> {
    /// How many terminals stand side by side on it, its body's included.
    pub fn places(&self) -> usize {
        let row: usize = self.row.iter().map(|s| if let Stood::Channel(_, s) = s { roles_of(s).len() } else { 1 }).sum();
        row + self.body.map_or(0, body_places)
    }

    /// What stands at each place, left to right: the channel, or none for a terminal of the slot's own.
    pub fn stood(&self) -> Vec<Option<u32>> {
        let row = self.row.iter().flat_map(|s| match s {
            Stood::Channel(i, s) => vec![Some(*i); roles_of(s).len()],
            Stood::Terminal(_) => vec![None],
        });
        row.chain(std::iter::repeat_n(None, self.body.map_or(0, body_places))).collect()
    }
}

/// The part of a slot that goes down at once: the channels `from` to `to`, by index, that no page draws yet, with the
/// terminals that go with them, in one row; and the channels then still to place.
///
/// # Errors
/// None of those channels is left to draw, or a body no symbol draws.
pub fn part<'a>(doc: &'a Document, pc: &PageSlot, (from, to): (u32, u32)) -> Result<(SlotSheet<'a>, Vec<u32>), CmdError> {
    let (now, later): (Vec<u32>, Vec<u32>) = pc.missing.iter().partition(|i| (from..=to).contains(*i));
    if now.is_empty() && !pc.missing.is_empty() {
        let first = first_number(doc, pc.slot);
        let left = channels_words(first, &pc.missing);
        return Err(CmdError::refused(format!("None of those channels of {} is left to place. Still to place: {left}.", pc.tag)));
    }
    let pc = PageSlot { missing: now, ..pc.clone() };
    let room = Room { places: usize::MAX, signals: usize::MAX };
    let row = in_rows(doc, &pc, room, &later.iter().copied().collect())?.into_iter().next().unwrap_or_default();
    Ok((row, later))
}

/// The channels of `pc`, by index, that go down at once unless a person says otherwise: those one sheet of `page` takes.
///
/// # Errors
/// A body no symbol draws.
pub fn first_part(doc: &Document, page: PageId, pc: &PageSlot) -> Result<Option<(u32, u32)>, CmdError> {
    let sheets = sheets(doc, page, pc)?;
    let channels = sheets.iter().map(|s| &s.channels).find(|c| !c.is_empty());
    Ok(channels.and_then(|c| Some((*c.iter().min()?, *c.iter().max()?))))
}

/// One channel with the terminals that stay with it.
struct Group<'a> {
    row: Vec<Stood<'a>>,
    index: u32,
    /// Its own terminals, and with the commons that stand after it.
    signals: usize,
    places: usize,
    /// It shares a common with the channel after it.
    goes_on: bool,
}

/// How many terminals the sheet of `page` takes side by side.
fn places_on(doc: &Document, page: PageId) -> usize {
    let width = sheet::frame_width(&sheet::sheet_of(doc, page), &sheet::margins_of(doc, page));
    ((width - 2.0 * BESIDE_MM) / POINT_PITCH + 1e-6).floor().max(1.0) as usize
}

/// How many places a body takes: a step of the grid for each of its points on one edge.
fn body_places(s: &Starter) -> usize {
    (s.size().0 / POINT_PITCH).round().max(1.0) as usize
}

/// How many terminals stand side by side, and how many of them may be channels'.
#[derive(Debug, Clone, Copy)]
struct Room {
    places: usize,
    signals: usize,
}

/// What each sheet of the slot's page shows, the first on `page`.
///
/// # Errors
/// A body no symbol draws.
pub fn sheets<'a>(doc: &'a Document, page: PageId, pc: &PageSlot) -> Result<Vec<SlotSheet<'a>>, CmdError> {
    in_rows(doc, pc, Room { places: places_on(doc, page), signals: MAX_SIGNALS }, &BTreeSet::new())
}

/// The slot in rows that each fit in `room`. A terminal that serves only channels of `later` is left for when those go down.
///
/// # Errors
/// A body no symbol draws.
fn in_rows<'a>(doc: &'a Document, pc: &PageSlot, room: Room, later: &BTreeSet<u32>) -> Result<Vec<SlotSheet<'a>>, CmdError> {
    let cells = Cells::of(doc, pc.slot, &pc.missing);
    let drawn_here: BTreeSet<u32> = cells.0.iter().map(|(i, _)| *i).collect();
    let mut groups: Vec<Group<'a>> = Vec::new();
    for (i, s) in &cells.0 {
        let n = roles_of(s).len();
        groups.push(Group { row: vec![Stood::Channel(*i, s)], index: *i, signals: n, places: n, goes_on: false });
    }
    // Its supplies and what serves no channel here.
    let mut last: Vec<Stood<'a>> = Vec::new();
    let mut left = if pc.terminals { edge::not_drawn(doc, pc.slot) } else { Vec::new() };
    left.retain(|(_, served)| {
        let mut serves = served.iter().map(|i| u32::from(*i));
        !serves.clone().any(|i| later.contains(&i)) || serves.any(|i| drawn_here.contains(&i))
    });
    // A channel's own before the ones it shares.
    for alone in [true, false] {
        for (x, served) in left.iter().filter(|(_, served)| (served.len() == 1) == alone) {
            let here: Vec<u32> = served.iter().map(|i| u32::from(*i)).filter(|i| drawn_here.contains(i)).collect();
            let power = crate::plc::draw::is_power(x.role, served, pc.n);
            let to = here.iter().max().filter(|_| !power).and_then(|i| groups.iter().position(|g| g.index == *i));
            let Some(g) = to.and_then(|k| groups.get_mut(k)) else {
                last.push(Stood::Terminal(x));
                continue;
            };
            g.row.push(Stood::Terminal(x));
            g.places += 1;
            if alone {
                g.signals += 1;
            } else if x.role == TerminalRole::Common {
                let (from, to) = (here.iter().min().copied().unwrap_or(0), g.index);
                groups.iter_mut().filter(|g| g.index >= from && g.index < to).for_each(|g| g.goes_on = true);
            }
        }
    }
    let body = match (pc.body, pc.ty.drawn_as()) {
        (true, Some(key)) => Some(crate::symbols::catalogue::starter(key)),
        (true, None) => return Err(CmdError::refused("No body symbol for that type.")),
        (false, _) => None,
    };
    let Room { places: room, signals: most } = room;
    let ending = last.len() + body.map_or(0, body_places);
    // Beside the first channels while they leave half the sheet to those, else on a sheet of its own.
    let beside = ending <= room / 2;
    let mut out = vec![SlotSheet::default()];
    let (mut places, mut signals) = (if beside { ending } else { 0 }, 0);
    let mut rest = groups.as_slice();
    while !rest.is_empty() {
        // The channels that share a common with this one and with one another.
        let n = rest.iter().take_while(|g| g.goes_on).count().saturating_add(1).min(rest.len());
        let together = rest.get(..n).unwrap_or_default();
        let sum = |of: &[Group<'a>]| of.iter().fold((0, 0), |a, g| (a.0 + g.places, a.1 + g.signals));
        let fits = |used: (usize, usize), of: (usize, usize)| used.0 + of.0 <= room && used.1 + of.1 <= most;
        let whole = sum(together);
        let empty = out.last().is_none_or(|s| s.channels.is_empty());
        let take = if fits((places, signals), whole) {
            n
        } else if !empty && fits((0, 0), whole) {
            0
        } else {
            // More than a sheet takes: as many of them as fit, and one at the least.
            let some = (1..=n).take_while(|k| fits((places, signals), sum(together.get(..*k).unwrap_or_default()))).count();
            if some == 0 && empty { 1 } else { some }
        };
        if take == 0 {
            out.push(SlotSheet::default());
            (places, signals) = (0, 0);
            continue;
        }
        let (now, after) = rest.split_at(take);
        if let Some(sheet) = out.last_mut() {
            for g in now {
                sheet.row.extend(g.row.iter().copied());
                sheet.channels.push(g.index);
            }
        }
        let used = sum(now);
        (places, signals) = (places + used.0, signals + used.1);
        rest = after;
    }
    if beside || groups.is_empty() {
        // Supplies alone may be more than one sheet takes.
        let mut last = last.into_iter();
        if let Some(sheet) = out.first_mut() {
            sheet.row.extend(last.by_ref().take(room));
            sheet.body = body;
        }
        let more: Vec<Stood<'a>> = last.collect();
        out.extend(more.chunks(room).map(|c| SlotSheet { row: c.to_vec(), ..SlotSheet::default() }));
    } else {
        out.extend(last.chunks(room).map(|c| SlotSheet { row: c.to_vec(), ..SlotSheet::default() }));
        if let Some(sheet) = out.last_mut() {
            sheet.body = body;
        }
    }
    Ok(out)
}

/// How the rest of slot `pc` stands: as the channels drawn already, else as on a page of its own.
pub fn stand_now(doc: &Document, pc: &PageSlot) -> Stand {
    let drawn = doc.representations_of(Subject::Device(pc.slot)).find_map(|(_, r)| {
        crate::devices::tags::rep_starter(doc, r).filter(|s| crate::plc::channels::cell_type(s).is_some())?;
        crate::devices::tags::rep_definition(doc, r).map(|(_, pl)| Stand::of(&pl))
    });
    drawn.filter(|s| [Stand::TOP, Stand::BOTTOM].contains(s)).unwrap_or_else(|| stand_of(doc, pc.slot, pc.n))
}

/// How slot `c` of `n` channels stands on a page of its own, as the project's settings say for what it carries.
fn stand_of(doc: &Document, c: DeviceId, n: u32) -> Stand {
    let data = crate::plc::edit::slot_of(doc, c);
    let outputs = n > 0 && (0..n).all(|i| data.and_then(|m| m.signal_of(i)).is_some_and(crate::plc::address::shows_output));
    let entry = if outputs { &defaults::plc::POINTS_OUTPUTS } else { &defaults::plc::POINTS_INPUTS };
    match ecad_model::registry::resolve(doc, entry, ecad_model::registry::Scope::project()).choice() {
        // A slot with no channels has terminals on both edges, and one way up.
        Some(defaults::plc::PointsEdge::Bottom) if n > 0 => Stand::BOTTOM,
        _ => Stand::TOP,
    }
}

/// Draw `shown` on page `id`, a page not in the document yet (`ops` add it): its cells, terminals and body, appended to
/// `ops`. `used` are the pins given so far.
///
/// # Errors
/// A symbol that cannot be built, or the body's placement refused.
#[allow(clippy::too_many_arguments)]
pub fn plan_sheet(
    ledger: &Ledger, ids: &mut IdAllocator, high: &mut TagHigh, id: PageId, style: &Style, pc: &PageSlot, shown: &SlotSheet<'_>,
    used: &mut BTreeSet<String>, ops: &mut Vec<Op>,
) -> Result<(), CmdError> {
    let doc = ledger.document();
    let slot = pc.slot;
    let stand = stand_of(doc, slot, pc.n);
    // In millimetres of the sheet, then in drawing units.
    let k = sheet::unit_scale(doc.settings().length_unit);
    let (spec, m) = (sheet::sheet_of(doc, id), sheet::margins_of(doc, id));
    let (low, high_edge) = (m.bottom + sheet::keep_out(doc, id), f64::from(spec.height) - m.top);
    let up = |share: f64| low + share * (high_edge - low);
    let y = if stand == Stand::TOP { up(HEIGHT_UP.0).min(high_edge - OVER_MM) } else { up(HEIGHT_UP.1).max(low + OVER_MM) };
    let width = shown.places() as f64 * POINT_PITCH;
    let left = snapped(m.left + (sheet::frame_width(&spec, &m) - width) / 2.0);
    let at = Pt::new((left + POINT_PITCH / 2.0) * k, snapped(y) * k);
    plan_row(ledger, ids, high, id, style, pc, shown, RowAt { at, stand }, used, ops)
}

/// `v` on the snap.
fn snapped(v: f64) -> f64 {
    (v / SNAP).round() * SNAP
}

/// Where a row of a slot stands: its first terminal, on the page, and how it is turned.
#[derive(Debug, Clone, Copy)]
pub struct RowAt {
    pub at: Pt,
    pub stand: Stand,
}

/// Draw `shown` on page `id` with its first terminal at `place`: its cells, terminals and body, appended to `ops`. `used` are
/// the pins given so far.
///
/// # Errors
/// A symbol that cannot be built, or the body's placement refused.
#[allow(clippy::too_many_arguments)]
pub fn plan_row(
    ledger: &Ledger, ids: &mut IdAllocator, high: &mut TagHigh, id: PageId, style: &Style, pc: &PageSlot, shown: &SlotSheet<'_>, place: RowAt,
    used: &mut BTreeSet<String>, ops: &mut Vec<Op>,
) -> Result<(), CmdError> {
    let doc = ledger.document();
    let slot = pc.slot;
    let stand = place.stand;
    let k = sheet::unit_scale(doc.settings().length_unit);
    let (mut x, y) = (place.at.x / k - POINT_PITCH / 2.0, place.at.y / k);
    let cells = Cells(shown.row.iter().filter_map(|s| if let Stood::Channel(i, s) = s { Some((*i, *s)) } else { None }).collect());
    let defs = cells.definitions(doc, ids, ops)?;
    let numbered = numbered_for(doc, slot, None);
    for s in &shown.row {
        match s {
            Stood::Channel(i, s) => {
                let roles = roles_of(s);
                let pins = pins_for(doc, Some(slot), numbered, *i, &roles, used);
                let join = Join { index: *i, pins: roles.iter().copied().zip(pins).collect(), renumbered: Vec::new() };
                let w = s.size().0;
                let pl = stand.place(Pt::new(0.0, crate::symbols::cells::CELL_TOP), Pt::new((x + w / 2.0) * k, y * k));
                let def = defs.get(&s.key).copied().ok_or(CmdError::refused("No channel symbol draws its signals."))?;
                plan_cell(ids, id, style.clone(), def, s, slot, &join, pl, ops)?;
                x += w;
            }
            Stood::Terminal(t) => {
                let def = edge::definition(doc, ids, ops)?;
                edge::plan(ids, id, style, def, slot, t, Pt::new((x + POINT_PITCH / 2.0) * k, y * k), stand, ops)?;
                x += POINT_PITCH;
            }
        }
    }
    if let Some(s) = shown.body {
        let def = s.definition()?;
        // Its points on the line of the others: it is the run's power end.
        let line = def.connection_points.first().map_or(0.0, |td| td.at.y);
        let at = Pt::new((x + s.size().0 / 2.0) * k, y * k);
        let pl = stand.place(Pt::new(0.0, line), at);
        let plan = crate::devices::placing::plan_place(ledger, ids, high, id, style.clone(), s, pl, crate::devices::placing::Target::Join(slot))?;
        ops.extend(plan.ops);
    }
    Ok(())
}

/// The title of sheet `k` of a slot's page titled `title`, counted from 0: a further one has its number after it.
pub fn sheet_title(title: &str, k: usize) -> String {
    if k == 0 { title.to_string() } else { format!("{title} ({})", k.saturating_add(1)) }
}

/// The message of a slot's page made as the pages `numbers`.
pub fn page_message(numbers: &[String], title: &str, first: u32, pc: &PageSlot) -> String {
    let what = match (pc.missing.is_empty(), pc.body) {
        (false, _) => format!("{} {}", pc.tag, channels_words(first, &pc.missing)),
        (true, true) => "its body".to_string(),
        (true, false) => format!("{}'s supplies and commons", pc.tag),
    };
    let pages = if numbers.len() == 1 { "page" } else { "pages" };
    format!("Made {pages} {} \"{title}\" with {what}.", numbers.join(", "))
}
