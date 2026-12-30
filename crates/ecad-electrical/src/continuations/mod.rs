//! Continuation cross-references: every continuation arrow shows where its
//! other ends are, and arrows that go to the same place can share a caption.
//!
//! # Semantics
//! - A **continuation arrow** is a drawing aid, [`ecad_model::Aid::Continuation`]
//!   that joins its net to every arrow with the same name, and to the one a person linked it with. Its **other ends**
//!   ([`Joined`]) are the arrow it is linked with, else the other arrows of its name that are linked with none: on the
//!   reference index one [`Group::Continuation`] (keyed by the lowest aid ID, with implicit edges).
//! - Three texts stand where the arrow's symbol has its slots for them ([`text_set`]): the wire's number, the **reference text** and
//!   the description. In the built-in symbols the number is behind the arrow above the line, the reference text below it, and the
//!   description in front.
//! - The reference text lists its other ends' places in book order, then column, then
//!   row (`102-C-2, 103-B-5`), at most `continuation.places.max` of them then `+n`; one that waits for its other end
//!   shows `?`. The sorted list of a name is worked out
//!   once per derivation, so a group of m arrows costs O(m log m), never O(pages) per arrow.
//! - A **caption** is the aid's own caption (`setprop` key [`CAPTION_KEY`]). On each page, captioned arrows
//!   with the same caption and direction whose tips are no more than `continuation.caption.run_gap`
//!   apart form a **run**, drawn under one bracket with the caption (`runs`).
//! - Everything drawn here is derived, never stored, and refused as an edit ([`TEXT_DERIVED`]).
//!
//! # Update map
//! [`names_named`] says which names a commit's ops touch (arrows created, deleted, renamed,
//! captioned, moved, linked or unlinked, their definitions); `devices::Watch` compares what those
//! names show (`shown`) before and after, page by page, so only pages whose texts or runs changed
//! are redrawn. A renumbered or re-sheeted page adds the names with an arrow on it ([`names_on`]);
//! page order changes add those on the pages whose position changed; the reference style, sheet,
//! length unit and this area's keys ([`is_wide_key`]) redraw every page with an arrow. Every other
//! op names nothing.
//!
//! Excludes: commands (`ecad_engine::commands::continuation`), the arrow's name text (`crate::devices::texts`), checks.

pub mod commands;
use std::collections::{BTreeMap, BTreeSet};

use crate::CmdError;
use ecad_model::connectivity::continuation_key;
use ecad_model::{Aid, AidId, Document, Form, Op, PageId, Placement, Pt, Representation, RepresentationId, Subject};

use crate::references::devices::classify::Group;
use crate::references::devices::index::RefIndex;
use crate::references::devices::places::Places;
use crate::references::devices::table::{HAlign, Part, Shape, VAlign};
use ecad_model::look::Look;
use ecad_model::look::TextKind;
use ecad_model::look::TextTarget;
use ecad_model::objects::aid::ReferenceDirection;
use ecad_model::registry::Scope;
use ecad_model::{TextHAlign, TextVAlign};

/// The `setprop` key of a continuation's name.
pub(crate) const NAME_KEY: &str = "name";
/// The `setprop` key of a continuation's caption.
pub const CAPTION_KEY: &str = "caption";
/// The `setprop` key of a reference's direction, To or From.
pub const DIRECTION_KEY: &str = "direction";
/// The `setprop` key that switches an arrow's symbol.
pub const SYMBOL_KEY: &str = "symbol";
/// Most characters of a caption.
pub(crate) const MAX_CAPTION_CHARS: usize = 80;
/// Most lines a caption wraps to.
pub(crate) const MAX_CAPTION_LINES: usize = 3;
/// The narrowest a caption wraps to, millimetres.
pub(crate) const MIN_WRAP_MM: f64 = 25.0;
/// How far a bracket runs past the first and last arrow, millimetres.
pub(crate) const BRACKET_OVERHANG_MM: f64 = 1.5;
/// The gap between a bracket and its caption text, millimetres.
pub(crate) const CAPTION_TEXT_GAP_MM: f64 = 1.0;
/// Hover lines listing other ends before `+N more`.
pub(crate) const HOVER_ENDS: usize = 6;
/// Refusal of an edit of an arrow's reference text, bracket or caption (11).
pub const TEXT_DERIVED: &str =
    "The place written at a reference arrow says where the other arrow is and goes with its arrow: drag it, or hide it with Place Text (textplace).";
/// The caption rule, in words.
pub const CAPTION_RULE: &str = "A caption is 1 to 80 characters; \\n breaks it into lines.";

/// The part index of an arrow's reference text; a run's bracket, ticks and caption lines follow.
pub const REF_INDEX: u32 = 0;
const BRACKET_INDEX: u32 = 1;
const CAPTION_INDEX: u32 = 4;
/// An arrow's description, past every part of a run it may own.
const DESCRIPTION_INDEX: u32 = 100;

// ---------------------------------------------------------------- what an arrow is

/// Continuation `a`'s name and caption, when `a` is a continuation.
pub fn continuation(doc: &Document, a: AidId) -> Option<(Option<&str>, Option<&str>)> {
    match doc.aids().get(&a)? {
        Aid::Continuation { name, caption, .. } => Some((name.as_ref().map(|n| n.as_str()), caption.as_ref().map(|c| c.as_str()))),
        Aid::Box(_) | Aid::Outline(_) | Aid::Cloud(_) | Aid::Overview(_) => None,
    }
}

/// `To` or `From`, as every reference says it.
pub fn direction_word(d: ReferenceDirection) -> &'static str {
    match d {
        ReferenceDirection::To => "To",
        ReferenceDirection::From => "From",
    }
}

/// The name key of continuation `a` (`24V`), when it is a named continuation.
pub fn name_of(doc: &Document, a: AidId) -> Option<String> {
    continuation_key(doc.aids().get(&a)?)
}

/// The name of continuation `a` as typed, blank for none.
pub fn typed_name(doc: &Document, a: AidId) -> String {
    continuation(doc, a).and_then(|(n, _)| n).unwrap_or_default().to_string()
}

/// Its name, else what its wire carries ([`carried`]).
pub fn name_or_carried(doc: &Document, a: AidId) -> Option<String> {
    Some(typed_name(doc, a)).filter(|n| !n.trim().is_empty()).or_else(|| carried(doc, a))
}

/// What continuation `a` is called in a sentence or a list: its name, else what its wire carries, else what it is for.
pub fn display_name(doc: &Document, a: AidId) -> String {
    let words = || doc.representations_of(Subject::Aid(a)).find_map(|(r, _)| description_of(doc, r).map(str::to_string));
    name_or_carried(doc, a).or_else(words).unwrap_or_default()
}

/// What the wire on arrow `a` carries: its number, else its net's, else its potential's name.
pub fn carried(doc: &Document, a: AidId) -> Option<String> {
    use ecad_model::connectivity::wiring;
    let lines = || doc.connection_points_of(a).flat_map(|(t, _)| doc.routes_at(t));
    let of_wire = lines().filter_map(|r| crate::wires::routes::wire_of_route(doc, r)).find_map(|w| wiring::own_number(doc, w)).map(str::to_string);
    let conn = doc.connectivity();
    let net = || doc.connection_points_of(a).find_map(|(t, _)| conn.net(conn.net_of_connection_point(t)?));
    of_wire.or_else(|| wiring::number_seen(doc, net()?)).or_else(|| potential_of(doc, a))
}

/// The potential arrow `a` carries: that of the line on it, else its net's.
pub fn potential_of(doc: &Document, a: AidId) -> Option<String> {
    let conn = doc.connectivity();
    let own = doc.connection_points_of(a).flat_map(|(t, _)| doc.routes_at(t)).find_map(|r| doc.routes().get(&r)?.potential);
    own.map(|p| doc.settings().wiring.potential_name(p)).or_else(|| {
        let net = doc.connection_points_of(a).find_map(|(t, _)| conn.net(conn.net_of_connection_point(t)?))?;
        ecad_model::connectivity::wiring::net_potential(doc, net).name
    })
}

/// What a reference arrow's other ends are found by.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Joined {
    /// The arrows of this name key that are linked with none.
    Name(String),
    /// This arrow and the one linked with it, if any.
    Arrow(AidId),
}

/// What joins continuation `a`: its link before its name.
pub fn joined(doc: &Document, a: AidId) -> Option<Joined> {
    let aid = doc.aids().get(&a).filter(|x| x.kind() == ecad_model::AidKind::Continuation)?;
    Some(match (doc.linked_arrow(a), continuation_key(aid)) {
        (Some(b), _) => Joined::Arrow(a.min(b)),
        (None, Some(name)) => Joined::Name(name),
        (None, None) => Joined::Arrow(a),
    })
}

/// The arrows `by` joins, in ID order.
fn arrows_joined(doc: &Document, by: &Joined) -> Vec<AidId> {
    match by {
        Joined::Name(key) => doc.continuations_named(key).into_iter().filter(|a| doc.linked_arrow(*a).is_none()).collect(),
        Joined::Arrow(a) => match joined(doc, *a) {
            Some(Joined::Arrow(_)) => {
                let mut both: Vec<AidId> = doc.linked_arrow(*a).into_iter().chain([*a]).collect();
                both.sort();
                both
            }
            Some(Joined::Name(_)) | None => Vec::new(),
        },
    }
}

/// Whether arrow `a` has no other end yet.
pub fn waits(doc: &Document, a: AidId) -> bool {
    joined(doc, a).is_some_and(|by| arrows_joined(doc, &by).len() < 2)
}

/// The caption of continuation `a`, when it has one.
pub(crate) fn caption_of(doc: &Document, a: AidId) -> Option<&str> {
    continuation(doc, a)?.1.filter(|t| !t.trim().is_empty())
}

/// The group of the arrows joined `by` in `doc`: keyed by their lowest aid ID.
pub fn group_key(doc: &Document, by: &Joined) -> Option<Group> {
    arrows_joined(doc, by).first().map(|c| Group::Continuation(*c))
}

/// The group of the arrows joined `by` and its members: every symbol representation of each, in
/// aid then representation order. O(arrows of the name).
pub(crate) fn group_joined(doc: &Document, by: &Joined) -> Option<(Group, Vec<RepresentationId>)> {
    let ids = arrows_joined(doc, by);
    let g = Group::Continuation(*ids.first()?);
    let members: Vec<RepresentationId> =
        ids.iter().flat_map(|a| doc.representations_of(Subject::Aid(*a))).filter(|(_, r)| r.form == Form::Symbol).map(|(id, _)| id).collect();
    (!members.is_empty()).then_some((g, members))
}

/// The group a representation is a member of, when it is a continuation arrow's symbol.
pub(crate) fn group_of_rep(doc: &Document, r: &Representation) -> Option<Group> {
    let Subject::Aid(a) = r.subject else { return None };
    if r.form != Form::Symbol {
        return None;
    }
    group_key(doc, &joined(doc, a)?)
}

/// Where an arrow points, snapped to a quarter turn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Direction {
    Down,
    Up,
    Left,
    Right,
}

impl Direction {
    /// The unit vector along the arrow.
    fn unit(self) -> Pt {
        match self {
            Direction::Down => Pt::new(0.0, -1.0),
            Direction::Up => Pt::new(0.0, 1.0),
            Direction::Left => Pt::new(-1.0, 0.0),
            Direction::Right => Pt::new(1.0, 0.0),
        }
    }

    /// The opposite way.
    fn reversed(self) -> Direction {
        match self {
            Direction::Down => Direction::Up,
            Direction::Up => Direction::Down,
            Direction::Left => Direction::Right,
            Direction::Right => Direction::Left,
        }
    }

    /// Whether the arrow runs up or down (its text is rotated and its runs are along x).
    fn vertical(self) -> bool {
        matches!(self, Direction::Down | Direction::Up)
    }
}

/// The direction of an arrow placed at `pl`: from its connection point (local (0, 0)) to its tip
/// (local (0, −5)), snapped. `None` for a degenerate placement.
pub fn direction(pl: &Placement) -> Option<Direction> {
    let (o, t) = (pl.apply(Pt::new(0.0, 0.0)), pl.apply(Pt::new(0.0, -5.0)));
    let (dx, dy) = (t.x - o.x, t.y - o.y);
    if !(dx.is_finite() && dy.is_finite()) || (dx == 0.0 && dy == 0.0) {
        return None;
    }
    Some(if dx.abs() > dy.abs() {
        if dx > 0.0 { Direction::Right } else { Direction::Left }
    } else if dy < 0.0 {
        Direction::Down
    } else {
        Direction::Up
    })
}

/// Where an arrow symbol's tip is in its own frame: its connection point `2` (a symbol without one, the open head's 5 mm below the tail).
pub fn tip_local(def: &ecad_model::Definition) -> Pt {
    def.connection_points.iter().find(|p| p.key == ecad_model::PointKey::def("2")).map_or(Pt::new(0.0, -5.0), |p| p.at)
}

/// One drawn arrow: its symbol, its aid, its page, the end its description goes past and the way it goes (the tip and
/// the way it points, except an arrow whose wire is on its tip: its tail, and away from the wire).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Arrow {
    pub rep: RepresentationId,
    pub aid: AidId,
    pub page: PageId,
    pub tip: Pt,
    pub direction: Direction,
    /// Its end on the wire, where what stands behind the arrow ends.
    pub foot: Pt,
    /// The place stored for its reference text (`textplace` on the arrow), when one is.
    pub stored: Option<ecad_model::TextPlace>,
    /// Its placement and its body (tail to tip) as a box: what a stored place is measured from.
    pub placement: Placement,
    pub body: (Pt, Pt),
    /// Where its symbol puts its number, its place and its description ([`SlotText::ARROW`](ecad_model::SlotText::ARROW)).
    texts: [Stand; 3],
}

/// Where an arrow's symbol puts one of its texts: a slot of the symbol, whose arrow points down.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Stand {
    /// How far from the tail, the way the arrow points.
    along: f64,
    /// How far off the arrow's line, towards the side that is above it as the text reads.
    over: f64,
    halign: TextHAlign,
    valign: TextVAlign,
    /// It reads across the arrow, not along it.
    across: bool,
}

/// Where symbol `def` puts an arrow's three texts. One it has no slot for stands where the built-in open arrow has it.
fn stands(def: &ecad_model::Definition, scale: f64) -> [Stand; 3] {
    let built_in = crate::symbols::arrow_texts();
    ecad_model::SlotText::ARROW.map(|t| {
        let slot = def.texts.iter().chain(built_in).find(|s| s.text == t);
        slot.map_or(Stand { along: 0.0, over: 0.0, halign: TextHAlign::Left, valign: TextVAlign::Middle, across: false }, |s| Stand {
            along: -s.at.y * scale,
            over: -s.at.x * scale,
            halign: s.h,
            valign: s.v,
            across: ecad_model::TextTurn::nearest(s.rotation.0).is_upright(),
        })
    })
}

/// Arrow `rid` as drawn, when it is a continuation symbol with a valid placement.
pub fn arrow(doc: &Document, rid: RepresentationId) -> Option<Arrow> {
    let r = doc.representations().get(&rid)?;
    let Subject::Aid(c) = r.subject else { return None };
    if r.form != Form::Symbol || continuation(doc, c).is_none() {
        return None;
    }
    let (def, pl) = crate::devices::tags::rep_definition(doc, r)?;
    if !pl.is_valid() {
        return None;
    }
    let texts = stands(def, pl.scale);
    let tip = pl.apply(tip_local(def));
    tip.is_finite().then_some(())?;
    let direction = direction(&pl)?;
    let stored = r.texts.tag;
    let tail_at = pl.apply(Pt::new(0.0, 0.0));
    let body = (Pt::new(tail_at.x.min(tip.x), tail_at.y.min(tip.y)), Pt::new(tail_at.x.max(tip.x), tail_at.y.max(tip.y)));
    // A wire that runs on in the way the arrow points (it lands on the tip, or on the tail with the arrow lying along it)
    // is under the arrow's head: the free end is the tail, turned the other way.
    if wire_runs_along(doc, c, direction) {
        return Some(Arrow {
            rep: rid,
            aid: c,
            page: r.page,
            tip: tail_at,
            direction: direction.reversed(),
            foot: tip,
            stored,
            placement: pl,
            body,
            texts,
        });
    }
    Some(Arrow { rep: rid, aid: c, page: r.page, tip, direction, foot: tail_at, stored, placement: pl, body, texts })
}

// ---------------------------------------------------------------- a wire landing on an arrow

/// The arrow at connection point `t` on `page` that a wire landing on `t` from `from` (the wire's next point) turns to
/// face away from it, and the op that turns it half a turn about its point: only while the arrow has no wire yet, is
/// at the rotation it was placed with (not mirrored, not turned: one rotated by hand is never turned) and points at
/// `from`. The first wire to land on an arrow sets its direction; nothing turns it again. `None` otherwise.
pub fn face_away(doc: &Document, page: PageId, t: ecad_model::ConnectionPointId, from: Pt) -> Option<(RepresentationId, Op)> {
    let point = doc.connection_points().get(&t)?;
    let ecad_model::ConnectionPointOwner::Aid(c) = point.owner else { return None };
    // A wire on the tip is one running into the arrow's head: it points at the wire already and is never turned.
    if point.key.as_ref() != Some(&ecad_model::PointKey::def("1")) {
        return None;
    }
    let (rid, r) = doc.representations_of(Subject::Aid(c)).find(|(_, r)| r.page == page && r.form == Form::Symbol)?;
    let a = arrow(doc, rid)?;
    let item_id = *r.items.first()?;
    let item = doc.items().get(&item_id)?;
    let ecad_model::ItemKind::Symbol(inst) = &item.kind else { return None };
    let pl = inst.placement;
    if pl.mirror || pl.rotation.0 != 0.0 {
        return None;
    }
    // Already wired (at either of its places): its direction is set.
    let mine: Vec<_> = doc.connection_points_of(c).map(|(p, _)| p).collect();
    if doc.routes_on(page).filter_map(|x| doc.routes().get(&x)).any(|x| x.ends.iter().any(|e| e.point().is_some_and(|p| mine.contains(&p)))) {
        return None;
    }
    let at = pl.origin;
    let (dx, dy) = (from.x - at.x, from.y - at.y);
    let toward = if dx.abs() > dy.abs() {
        if dx > 0.0 { Direction::Right } else { Direction::Left }
    } else if dy < 0.0 {
        Direction::Down
    } else {
        Direction::Up
    };
    if a.direction != toward || (dx == 0.0 && dy == 0.0) {
        return None;
    }
    let mut after = item.clone();
    if let ecad_model::ItemKind::Symbol(i) = &mut after.kind {
        i.placement.rotation = ecad_model::geometry::units::Radians(std::f64::consts::PI);
    }
    Some((rid, Op::ModifyItem { id: item_id, before: item.clone(), after }))
}

/// Box `b` half a turn about `at`: where an arrow's body lies once [`face_away`] turns it.
pub fn turned_box(b: (Pt, Pt), at: Pt) -> (Pt, Pt) {
    (Pt::new(2.0 * at.x - b.1.x, 2.0 * at.y - b.1.y), Pt::new(2.0 * at.x - b.0.x, 2.0 * at.y - b.0.y))
}

// ---------------------------------------------------------------- settings

/// The `continuation` area's values for a project, resolved once per derivation.
#[derive(Debug, Clone, Copy)]
struct Settings {
    max: usize,
    gap: f64,
    run_gap: f64,
    caption_gap: f64,
    tick: f64,
    overhang: f64,
    text_gap: f64,
    min_wrap: f64,
    ref_height: f64,
    caption_height: f64,
}

impl Settings {
    fn of(doc: &Document, m: &dyn Look) -> Settings {
        use crate::defaults::continuations as c;
        let len = |e: &ecad_model::registry::Entry| ecad_model::registry::resolve(doc, e, Scope::project()).length(doc);
        let mm = |x: f64| match doc.settings().length_unit {
            ecad_model::LengthUnit::Millimetre => x,
            ecad_model::LengthUnit::Inch => x / 25.4,
        };
        let max = ecad_model::registry::resolve(doc, &c::PLACES_MAX, Scope::project()).number();
        Settings {
            max: if max.is_finite() { (max.round() as usize).clamp(1, 10) } else { 3 },
            gap: len(&c::REFERENCE_GAP),
            run_gap: len(&c::CAPTION_RUN_GAP),
            caption_gap: len(&c::CAPTION_GAP),
            tick: len(&c::CAPTION_TICK),
            overhang: mm(BRACKET_OVERHANG_MM),
            text_gap: mm(CAPTION_TEXT_GAP_MM),
            min_wrap: mm(MIN_WRAP_MM),
            ref_height: m.text_style(doc, TextKind::Reference).height,
            caption_height: m.text_style(doc, TextKind::ContinuationCaption).height,
        }
    }
}

// ---------------------------------------------------------------- other ends

/// One other end: its symbol, its sort key (`None` when it cannot be located) and its text.
#[derive(Debug, Clone, PartialEq)]
pub struct End {
    pub rep: RepresentationId,
    pub page: PageId,
    pub key: Option<(usize, u32, u32)>,
    pub text: String,
}

/// The arrows joined `by`, sorted (book position, column, row, then ID; unlocated last, shown `?`).
/// O(m log m).
pub fn ends_joined(doc: &Document, places: &mut Places<'_>, by: &Joined) -> Vec<End> {
    let Some((_, members)) = group_joined(doc, by) else { return Vec::new() };
    let unlocated = ecad_model::connectivity::derive::unlocated(doc.settings().reference_style()).to_string();
    let mut out: Vec<End> = members
        .into_iter()
        .filter_map(|rid| {
            let r = doc.representations().get(&rid)?;
            let (key, text) = match places.sorted(r.page, crate::references::devices::classify::anchor(doc, r)) {
                Some((k, t)) => (Some(k), t),
                None => (None, unlocated.clone()),
            };
            Some(End { rep: rid, page: r.page, key, text })
        })
        .collect();
    out.sort_by(|a, b| match (a.key, b.key) {
        (Some(x), Some(y)) => x.cmp(&y).then(a.rep.cmp(&b.rep)),
        (Some(_), None) => std::cmp::Ordering::Less,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (None, None) => a.rep.cmp(&b.rep),
    });
    out
}

/// The text arrow `me` shows from its name's sorted ends: the others, at most `max`, then `+n`.
/// Empty when it has no other end.
/// `member`: `me` is one of `ends` (always so for a drawn arrow), so the others are one fewer.
fn text_for(ends: &[End], me: RepresentationId, member: bool, max: usize) -> String {
    // O(max) per arrow, never O(group): the first `max` others, and how many more there are.
    let mut words: Vec<&str> = ends.iter().filter(|e| e.rep != me).take(max).map(|e| e.text.as_str()).collect();
    let others = ends.len().saturating_sub(usize::from(member));
    let more = others.saturating_sub(words.len());
    let tail = format!("+{more}");
    if more > 0 {
        words.push(&tail);
    }
    words.join(", ")
}

/// The other ends of arrow `rep` (every one, sorted), for hover, Properties and Go to.
pub(crate) fn other_ends(doc: &Document, rep: RepresentationId) -> Vec<End> {
    let Some(a) = arrow(doc, rep) else { return Vec::new() };
    let Some(by) = joined(doc, a.aid) else { return Vec::new() };
    let mut places = Places::new(doc);
    ends_joined(doc, &mut places, &by).into_iter().filter(|e| e.rep != rep).collect()
}

/// The sorted ends of each name, worked out at most once per derivation.
struct Cache<'m> {
    settings: Settings,
    ends: BTreeMap<Joined, Vec<End>>,
    /// What measures the texts.
    m: &'m dyn Look,
}

impl<'m> Cache<'m> {
    fn new(doc: &Document, m: &'m dyn Look) -> Cache<'m> {
        Cache { settings: Settings::of(doc, m), ends: BTreeMap::new(), m }
    }

    /// The width of `value` in `kind`'s style.
    fn width(&mut self, doc: &Document, kind: TextKind, value: &str) -> f64 {
        self.m.text_width(doc, kind, value)
    }

    fn ends(&mut self, doc: &Document, places: &mut Places<'_>, by: Joined) -> &[End] {
        self.ends.entry(by).or_insert_with_key(|by| ends_joined(doc, places, by))
    }

    /// The reference text arrow `a` shows, and whether it waits for its other end (`?`).
    fn text(&mut self, doc: &Document, places: &mut Places<'_>, a: &Arrow) -> (String, bool) {
        let max = self.settings.max;
        let text = joined(doc, a.aid).map(|by| text_for(self.ends(doc, places, by), a.rep, true, max)).unwrap_or_default();
        if text.is_empty() {
            (ecad_model::connectivity::derive::unlocated(doc.settings().reference_style()).to_string(), true)
        } else {
            (text, false)
        }
    }
}

// ---------------------------------------------------------------- drawing

/// One of the three texts of a reference arrow, by where it stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextPlaceOf {
    /// The wire's number.
    Number,
    /// Where the other end is.
    Place,
    /// What it is for.
    Description,
}

/// Where a text is set: its alignment point, its alignment there and its turn.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Set {
    pub at: Pt,
    pub halign: TextHAlign,
    pub valign: TextVAlign,
    pub rotation: ecad_model::TextTurn,
}

/// Where text `of` stands on arrow `a`: where its symbol puts it, whatever is near it (one that runs into something is the
/// drafter's to clear). It goes with the arrow every way the arrow points, but keeps its side of the line and never reads upside
/// down: what the symbol has above the line stays above it.
pub fn text_set(a: &Arrow, of: TextPlaceOf) -> Set {
    let Stand { along, over, halign, valign, across } = match of {
        TextPlaceOf::Number => a.texts[0],
        TextPlaceOf::Place => a.texts[1],
        TextPlaceOf::Description => a.texts[2],
    };
    let u = a.direction.unit();
    let vertical = a.direction.vertical();
    // Above the line as a text along it reads.
    let up = if vertical { Pt::new(-over, 0.0) } else { Pt::new(0.0, over) };
    let at = Pt::new(a.foot.x + u.x * along + up.x, a.foot.y + u.y * along + up.y);
    // A symbol's arrow points down, against the way a text along it reads.
    let onward = matches!(a.direction, Direction::Right | Direction::Up);
    let (turn_h, turn_v) = if across { (!vertical, matches!(a.direction, Direction::Up | Direction::Left)) } else { (onward, false) };
    let halign = match halign {
        TextHAlign::Left if turn_h => TextHAlign::Right,
        TextHAlign::Right if turn_h => TextHAlign::Left,
        h => h,
    };
    let valign = match valign {
        TextVAlign::Top if turn_v => TextVAlign::Bottom,
        TextVAlign::Bottom | TextVAlign::Baseline if turn_v => TextVAlign::Top,
        v => v,
    };
    let rotation = if vertical == across { ecad_model::TextTurn::Upright } else { ecad_model::TextTurn::Quarter };
    Set { at, halign, valign, rotation }
}

/// The gap between a reference and a text placed beside it.
pub fn text_gap(doc: &Document) -> f64 {
    ecad_model::registry::resolve(doc, &crate::defaults::continuations::REFERENCE_GAP, Scope::project()).length(doc)
}

/// Where arrow `a`'s reference text is drawn now (its alignment point).
pub fn reference_place(doc: &Document, a: &Arrow) -> Pt {
    let gap = text_gap(doc);
    let stored = a.stored.filter(|t| t.shown).and_then(|t| t.place);
    let placed = stored.and_then(|pl| crate::devices::text_place::placed(pl, &a.placement, a.body.0, a.body.1, gap));
    placed.map_or_else(|| text_set(a, TextPlaceOf::Place).at, |p| p.0)
}

/// The radians a text turned `t` is drawn at.
fn turned(t: ecad_model::TextTurn) -> f64 {
    if t.is_upright() { 0.0 } else { std::f64::consts::FRAC_PI_2 }
}

/// The alignment of a part, from a text's.
fn aligned(h: TextHAlign, v: TextVAlign) -> (HAlign, VAlign) {
    let h = match h {
        TextHAlign::Left => HAlign::Left,
        TextHAlign::Center => HAlign::Center,
        TextHAlign::Right => HAlign::Right,
    };
    let v = match v {
        TextVAlign::Top => VAlign::Top,
        TextVAlign::Middle => VAlign::Middle,
        TextVAlign::Bottom => VAlign::Bottom,
        TextVAlign::Baseline => VAlign::Baseline,
    };
    (h, v)
}

/// The description of drawn arrow `rep`: what it is for (`TO PSU`).
pub fn description_of(doc: &Document, rep: RepresentationId) -> Option<&str> {
    doc.representations().get(&rep)?.description.as_ref().map(|d| d.as_str())
}

/// Arrow `a`'s description as a part, in front of it.
fn description_part(doc: &Document, a: &Arrow, s: &Settings) -> Option<Part> {
    let value = description_of(doc, a.rep)?.to_string();
    let Set { at, halign, valign, rotation } = text_set(a, TextPlaceOf::Description);
    let (halign, valign) = aligned(halign, valign);
    let shape = Shape::Text { kind: TextKind::ContinuationCaption, at, value, height: s.caption_height, halign, valign, rotation: turned(rotation) };
    Some(Part { rep: a.rep, index: DESCRIPTION_INDEX, shape, aci: None, row: None, bar: false, place: false })
}

/// Arrow `a`'s reference text as a part: where its symbol puts it, or where `textplace` did. It is a place, coloured as every place
/// is; the `?` of one that waits is none, and is red as an orphan (`ecad.orphan`).
fn reference_part(a: &Arrow, value: String, waits: bool, s: &Settings) -> Part {
    let Set { mut at, mut halign, mut valign, mut rotation } = text_set(a, TextPlaceOf::Place);
    // A place stored with `textplace` overrides the fixed one: beside the arrow's body or at a point, turned as asked.
    if let Some(tp) = a.stored.filter(|t| t.shown) {
        rotation = tp.rotation;
        if let Some((p, h, v)) = tp.place.and_then(|pl| crate::devices::text_place::placed(pl, &a.placement, a.body.0, a.body.1, s.gap)) {
            (at, halign, valign) = (p, h, v);
        }
    }
    let (halign, valign) = aligned(halign, valign);
    Part {
        rep: a.rep,
        index: REF_INDEX,
        shape: Shape::Text { kind: TextKind::Reference, at, value, height: s.ref_height, halign, valign, rotation: turned(rotation) },
        aci: waits.then_some(crate::references::cables::ORPHAN_ACI),
        row: None,
        bar: false,
        place: !waits,
    }
}

/// The texts of arrow `a` drawn as parts: where its other ends are, and its description.
fn arrow_parts(doc: &Document, places: &mut Places<'_>, cache: &mut Cache<'_>, a: &Arrow) -> Vec<Part> {
    let mut out = Vec::new();
    if a.stored.is_none_or(|t| t.shown) {
        let (value, waits) = cache.text(doc, places, a);
        out.push(reference_part(a, value, waits, &cache.settings));
    }
    let shown = || cache.m.shown(doc, TextTarget::page(a.page), TextKind::ContinuationCaption) != ecad_model::look::Shown::Off;
    out.extend(description_part(doc, a, &cache.settings).filter(|_| shown()));
    out
}

/// The arrows drawn on `page`, in representation order.
fn arrows_on(doc: &Document, page: PageId) -> Vec<Arrow> {
    doc.representations_on(page).filter_map(|(rid, _)| arrow(doc, rid)).collect()
}

/// The caption runs among `arrows` (one page): same caption, same direction, ordered across the
/// direction, split where neighbouring tips are more than the run gap apart.
fn runs<'a>(doc: &'a Document, arrows: &[Arrow], run_gap: f64) -> Vec<(&'a str, Vec<Arrow>)> {
    let mut by: BTreeMap<(&'a str, Direction), Vec<Arrow>> = BTreeMap::new();
    for a in arrows {
        if let Some(c) = caption_of(doc, a.aid) {
            by.entry((c.trim(), a.direction)).or_default().push(*a);
        }
    }
    let mut out = Vec::new();
    for ((caption, dir), mut list) in by {
        let across = |a: &Arrow| if dir.vertical() { a.tip.x } else { a.tip.y };
        list.sort_by(|a, b| across(a).total_cmp(&across(b)).then(a.rep.cmp(&b.rep)));
        let mut run: Vec<Arrow> = Vec::new();
        for a in list {
            if run.last().is_some_and(|l| across(&a) - across(l) > run_gap) {
                out.push((caption, std::mem::take(&mut run)));
            }
            run.push(a);
        }
        if !run.is_empty() {
            out.push((caption, run));
        }
    }
    out
}

/// The captions of arrows that face each other or leave one another along one line (an arrow in and one out of a box):
/// same caption, same axis, tips on one line, at least two directions. Each is one caption for the pair, not a run per
/// direction. The arrows that belong to no pair are returned as they were.
fn pairs<'a>(doc: &'a Document, arrows: &[Arrow]) -> (Vec<(&'a str, Vec<Arrow>)>, Vec<Arrow>) {
    const SAME_LINE: f64 = 0.5;
    let mut by: BTreeMap<(&'a str, bool), Vec<Arrow>> = BTreeMap::new();
    for a in arrows {
        if let Some(c) = caption_of(doc, a.aid) {
            by.entry((c.trim(), a.direction.vertical())).or_default().push(*a);
        }
    }
    let mut paired: Vec<(&'a str, Vec<Arrow>)> = Vec::new();
    let mut taken: BTreeSet<RepresentationId> = BTreeSet::new();
    for ((caption, vertical), list) in by {
        let across = |a: &Arrow| if vertical { a.tip.x } else { a.tip.y };
        let mut lines: Vec<Vec<Arrow>> = Vec::new();
        for a in list {
            match lines.iter_mut().find(|l| l.first().is_some_and(|f| (across(f) - across(&a)).abs() <= SAME_LINE)) {
                Some(l) => l.push(a),
                None => lines.push(vec![a]),
            }
        }
        for l in lines {
            if l.iter().any(|a| a.direction != l[0].direction) {
                taken.extend(l.iter().map(|a| a.rep));
                paired.push((caption, l));
            }
        }
    }
    let rest = arrows.iter().filter(|a| !taken.contains(&a.rep)).copied().collect();
    (paired, rest)
}

/// One caption for a pair of arrows on one line: beside the line, between the arrows, turned to run along it, as parts
/// of the lowest-ID arrow. A vertical pair's caption reads upward on the right of the line; a horizontal pair's reads
/// across below it.
fn pair_parts(doc: &Document, cache: &mut Cache<'_>, caption: &str, pair: &[Arrow], page: PageId) -> Vec<Part> {
    let Some(owner) = pair.iter().map(|a| a.rep).min() else { return Vec::new() };
    let Some(first) = pair.first() else { return Vec::new() };
    if cache.m.shown(doc, TextTarget::page(page), TextKind::ContinuationCaption) == ecad_model::look::Shown::Off {
        return Vec::new();
    }
    let s = cache.settings;
    let vertical = first.direction.vertical();
    let (along, across): (Vec<f64>, f64) =
        if vertical { (pair.iter().map(|a| a.tip.y).collect(), first.tip.x) } else { (pair.iter().map(|a| a.tip.x).collect(), first.tip.y) };
    let lo = along.iter().copied().fold(f64::INFINITY, f64::min);
    let hi = along.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let mid = (lo + hi) / 2.0;
    let lines = wrap(doc, cache, caption, (hi - lo).max(s.min_wrap));
    let h = s.caption_height;
    let pitch = h * 1.6;
    let mut out = Vec::new();
    for (i, line) in lines.into_iter().enumerate() {
        let off = s.text_gap + i as f64 * pitch;
        let (at, halign, valign, rotation) = if vertical {
            (Pt::new(across + off, mid), HAlign::Center, VAlign::Top, std::f64::consts::FRAC_PI_2)
        } else {
            (Pt::new(mid, across - off), HAlign::Center, VAlign::Top, 0.0)
        };
        if at.is_finite() {
            let index = CAPTION_INDEX.saturating_add(u32::try_from(i).unwrap_or(u32::MAX));
            out.push(Part {
                rep: owner,
                index,
                shape: Shape::Text { kind: TextKind::ContinuationCaption, at, value: line, height: h, halign, valign, rotation },
                aci: None,
                row: None,
                bar: false,
                place: false,
            });
        }
    }
    out
}

/// Every caption part of `arrows` (one page): a pair's one caption, then each run's bracket and caption.
fn caption_parts(doc: &Document, cache: &mut Cache<'_>, arrows: &[Arrow], page: PageId) -> Vec<Part> {
    let (paired, rest) = pairs(doc, arrows);
    let mut out = Vec::new();
    for (caption, pair) in &paired {
        out.extend(pair_parts(doc, cache, caption, pair, page));
    }
    for (caption, run) in runs(doc, &rest, cache.settings.run_gap) {
        out.extend(run_parts(doc, cache, caption, &run, page));
    }
    out
}

/// A caption wrapped to `width` at word breaks, at most [`MAX_CAPTION_LINES`] lines, the last
/// ending with `…` when the caption is longer.
fn wrap(doc: &Document, cache: &mut Cache<'_>, caption: &str, width: f64) -> Vec<String> {
    let mut fits = |t: &str| cache.width(doc, TextKind::ContinuationCaption, t) <= width;
    let mut lines: Vec<String> = Vec::new();
    // Each typed line is wrapped on its own, so a break stays a break.
    for para in caption.split('\n') {
        let mut first = true;
        for word in para.split_whitespace() {
            match lines.last_mut() {
                Some(l) if !first && fits(&format!("{l} {word}")) => {
                    l.push(' ');
                    l.push_str(word);
                }
                _ => lines.push(word.to_string()),
            }
            first = false;
        }
    }
    if lines.len() > MAX_CAPTION_LINES {
        lines.truncate(MAX_CAPTION_LINES);
        if let Some(last) = lines.last_mut() {
            while !last.is_empty() && !fits(&format!("{last}…")) {
                last.pop();
            }
            let trimmed = last.trim_end().to_string();
            *last = format!("{trimmed}…");
        }
    }
    lines
}

/// One run's bracket, ticks and caption lines, as parts of its lowest-ID arrow.
fn run_parts(doc: &Document, cache: &mut Cache<'_>, caption: &str, run: &[Arrow], page: PageId) -> Vec<Part> {
    let Some(owner) = run.iter().map(|a| a.rep).min() else { return Vec::new() };
    let Some(first) = run.first() else { return Vec::new() };
    let dir = first.direction;
    let d = dir.unit();
    let s = cache.settings;
    // How far past each tip its description reaches, along the arrow.
    let mut reach = f64::NEG_INFINITY;
    for a in run {
        reach = reach.max(a.tip.x * d.x + a.tip.y * d.y);
        if let Some(words) = description_of(doc, a.rep) {
            let set = text_set(a, TextPlaceOf::Description);
            let along = set.rotation.is_upright() != dir.vertical();
            let long = if along { cache.width(doc, TextKind::ContinuationCaption, words) } else { s.caption_height };
            reach = reach.max(set.at.x * d.x + set.at.y * d.y + long);
        }
    }
    let along = reach + s.caption_gap;
    let across: Vec<f64> = run.iter().map(|a| if dir.vertical() { a.tip.x } else { a.tip.y }).collect();
    let lo = across.iter().copied().fold(f64::INFINITY, f64::min) - s.overhang;
    let hi = across.iter().copied().fold(f64::NEG_INFINITY, f64::max) + s.overhang;
    // A point at `t` across and `u` along the arrow.
    let at = |t: f64, u: f64| if dir.vertical() { Pt::new(t, u * d.y) } else { Pt::new(u * d.x, t) };
    let (a, b) = (at(lo, along), at(hi, along));
    let back = |p: Pt| Pt::new(p.x - d.x * s.tick, p.y - d.y * s.tick);
    if !(a.is_finite() && b.is_finite()) {
        return Vec::new();
    }
    let part = |index: u32, shape: Shape| Part { rep: owner, index, shape, aci: None, row: None, bar: false, place: false };
    let mut out = vec![
        part(BRACKET_INDEX, Shape::Line(a, b)),
        part(BRACKET_INDEX + 1, Shape::Line(a, back(a))),
        part(BRACKET_INDEX + 2, Shape::Line(b, back(b))),
    ];
    if cache.m.shown(doc, TextTarget::page(page), TextKind::ContinuationCaption) == ecad_model::look::Shown::Off {
        return out;
    }
    let lines = wrap(doc, cache, caption, (hi - lo).max(s.min_wrap));
    let h = s.caption_height;
    // A cap height and the space under it.
    let pitch = h * 1.6;
    let n = lines.len() as f64;
    let mid = (lo + hi) / 2.0;
    for (i, line) in lines.into_iter().enumerate() {
        let i_f = i as f64;
        let (p, halign, valign) = match dir {
            Direction::Down => (Pt::new(mid, a.y - s.text_gap - i_f * pitch), HAlign::Center, VAlign::Top),
            Direction::Up => (Pt::new(mid, a.y + s.text_gap + (n - 1.0 - i_f) * pitch), HAlign::Center, VAlign::Bottom),
            Direction::Right => (Pt::new(a.x + s.text_gap, mid + ((n - 1.0) / 2.0 - i_f) * pitch), HAlign::Left, VAlign::Middle),
            Direction::Left => (Pt::new(a.x - s.text_gap, mid + ((n - 1.0) / 2.0 - i_f) * pitch), HAlign::Right, VAlign::Middle),
        };
        if p.is_finite() {
            let index = CAPTION_INDEX.saturating_add(u32::try_from(i).unwrap_or(u32::MAX));
            out.push(part(index, Shape::Text { kind: TextKind::ContinuationCaption, at: p, value: line, height: h, halign, valign, rotation: 0.0 }));
        }
    }
    out
}

/// Every continuation part drawn on `page`: each arrow's reference text, then
/// each caption run's bracket and caption. O(the page's arrows and their names' arrows).
pub fn parts_on_page_measured(doc: &Document, places: &mut Places<'_>, page: PageId, m: &dyn Look) -> Vec<Part> {
    let arrows = arrows_on(doc, page);
    if arrows.is_empty() {
        return Vec::new();
    }
    let mut cache = Cache::new(doc, m);
    page_parts(doc, places, &mut cache, page, &arrows)
}

fn page_parts(doc: &Document, places: &mut Places<'_>, cache: &mut Cache<'_>, page: PageId, arrows: &[Arrow]) -> Vec<Part> {
    let mut out = Vec::new();
    for a in arrows {
        out.extend(arrow_parts(doc, places, cache, a));
    }
    out.extend(caption_parts(doc, cache, arrows, page));
    out
}

/// What the arrows of names `names` show, by page: their reference texts, and every caption run
/// part on a page that holds one of them. For comparing before and after a commit.
pub fn shown_measured(doc: &Document, places: &mut Places<'_>, names: &BTreeSet<Joined>, m: &dyn Look) -> BTreeMap<PageId, Vec<Part>> {
    let mut out: BTreeMap<PageId, Vec<Part>> = BTreeMap::new();
    if names.is_empty() {
        return out;
    }
    let mut cache = Cache::new(doc, m);
    let mut pages: BTreeSet<PageId> = BTreeSet::new();
    for n in names {
        let Some((_, members)) = group_joined(doc, n) else { continue };
        for rid in members {
            let Some(a) = arrow(doc, rid) else { continue };
            pages.insert(a.page);
            let parts = arrow_parts(doc, places, &mut cache, &a);
            out.entry(a.page).or_default().extend(parts);
        }
    }
    for page in pages {
        let arrows: Vec<Arrow> = arrows_on(doc, page).into_iter().filter(|a| caption_of(doc, a.aid).is_some()).collect();
        let parts = caption_parts(doc, &mut cache, &arrows, page);
        out.entry(page).or_default().extend(parts);
    }
    out
}

// ---------------------------------------------------------------- per commit

/// The names the references of the project share, those of linked ones left out, with how many ends each has; those waiting
/// for a second end first.
pub fn names_shared(doc: &Document) -> Vec<(String, usize)> {
    let mut out: Vec<(String, usize)> = Vec::new();
    let mut last = String::new();
    for (key, a) in doc.continuation_names().filter(|(_, a)| doc.linked_arrow(*a).is_none()) {
        match out.last_mut().filter(|_| key == last) {
            Some((_, n)) => *n += 1,
            None => {
                out.push((display_name(doc, a), 1));
                last = key.to_string();
            }
        }
    }
    out.sort_by_key(|(_, n)| *n > 1);
    out
}

/// The continuation names `ops` could change the texts or runs of, looked up in `doc` (called on
/// the state before and after the ops).
pub fn names_named(doc: &Document, ops: &[Op]) -> BTreeSet<Joined> {
    let mut out = BTreeSet::new();
    for e in &ecad_model::document::effect::Effects::of(ops) {
        names_named_by(doc, e, &mut out);
    }
    out
}

/// One effect of [`names_named`]: adds to `out` the continuation names `effect` could change the
/// texts or runs of, looked up in `doc`.
pub(crate) fn names_named_by(doc: &Document, effect: &ecad_model::document::effect::Effect<'_>, out: &mut BTreeSet<Joined>) {
    use ecad_model::document::effect::Effect;
    let rep = |out: &mut BTreeSet<Joined>, r: &Representation| {
        if let Subject::Aid(a) = r.subject {
            out.extend(joined(doc, a));
        }
    };
    match effect {
        Effect::Item { id, .. } => {
            if let Some((_, r)) = doc.representation_of_item(*id) {
                rep(out, r);
            }
        }
        Effect::Rep { before, after, .. } => {
            for r in before.iter().chain(after.iter()) {
                rep(out, r);
            }
        }
        Effect::Aid { id, before, after } => {
            for a in before.iter().chain(after.iter()).filter(|a| a.kind() == ecad_model::AidKind::Continuation) {
                out.extend(continuation_key(a).map(Joined::Name));
                out.extend([Some(*id), a.continuation_link()].into_iter().flatten().map(Joined::Arrow));
            }
        }
        Effect::Definition { id, .. } => {
            for item in doc.items_using(*id) {
                if let Some((_, r)) = doc.representation_of_item(item) {
                    rep(out, r);
                }
            }
        }
        Effect::Page { .. }
        | Effect::Layer { .. }
        | Effect::Device { .. }
        | Effect::DeviceDefinition { .. }
        | Effect::DeviceLink { .. }
        | Effect::ConnectionPoint { .. }
        | Effect::Wire { .. }
        | Effect::Route { .. }
        | Effect::Cable { .. }
        | Effect::Prop { .. }
        | Effect::Settings { .. }
        | Effect::Version { .. }
        | Effect::Folder { .. }
        | Effect::Style { .. }
        | Effect::Standard { .. }
        | Effect::FieldRule { .. }
        | Effect::CheckChoice
        | Effect::BomOrder
        | Effect::OutputSet
        | Effect::Report
        | Effect::Designation { .. }
        | Effect::Project { .. }
        | Effect::LoosePart { .. }
        | Effect::Enclosure { .. }
        | Effect::PanelItem { .. }
        | Effect::Underlay { .. }
        | Effect::Image { .. }
        | Effect::Attachment { .. }
        | Effect::PlacedImage { .. } => {}
    }
}

/// The names of the arrows on `page` (through the page index and the reference index).
pub(crate) fn names_on(doc: &Document, idx: &RefIndex, page: PageId) -> BTreeSet<Joined> {
    doc.representations_on(page)
        .filter(|(rid, _)| matches!(idx.member(*rid), Some((Group::Continuation(_), _))))
        .filter_map(|(_, r)| match r.subject {
            Subject::Aid(a) => joined(doc, a),
            _ => None,
        })
        .collect()
}

/// Whether a project key redraws every page with an arrow: this area's keys, the reference and
/// caption texts' style choices (`text.reference.style`, `text.continuation_caption.style`) and
/// the project font. A change inside those text styles is [`is_wide_style`].
pub(crate) fn is_wide_key(key: &str) -> bool {
    ecad_model::naming::keys::in_area(key, ecad_model::naming::keys::Area::Continuation)
        || matches!(ecad_model::naming::keys::text_kind(key), Some("reference" | "continuation_caption"))
        || key == ecad_model::look::FONT_KEY
}

/// Whether a change of text style `id` redraws every page with an arrow: it is the
/// style the reference or the caption text uses.
pub(crate) fn is_wide_style(doc: &Document, look: &dyn Look, id: &ecad_model::StyleRef) -> bool {
    use ecad_model::look::TextKind;
    let at = ecad_model::registry::Scope::project();
    *id == look.style_ref(doc, TextKind::Reference, at) || *id == look.style_ref(doc, TextKind::ContinuationCaption, at)
}

// ---------------------------------------------------------------- captions

/// Refusal of an aid ID that names no continuation arrow.
pub const NO_SUCH_ARROW: &str = "There is no such reference arrow.";

/// The caption to store on aid `a` for a typed `value`: `None` removes it.
///
/// # Errors
/// `a` is not a continuation arrow, or the caption breaks [`CAPTION_RULE`].
pub(crate) fn caption_value(doc: &Document, a: AidId, value: Option<&str>) -> Result<Option<String>, CmdError> {
    match doc.aids().get(&a) {
        Some(Aid::Continuation { .. }) => caption_text(value),
        Some(Aid::Box(_)) => Err(CmdError::refused("Only reference arrows have a caption; that is a location box.")),
        Some(Aid::Outline(_) | Aid::Cloud(_) | Aid::Overview(_)) | None => Err(CmdError::refused(NO_SUCH_ARROW)),
    }
}

/// A typed caption, checked: `None` (remove) for nothing or blanks.
///
/// # Errors
/// [`CAPTION_RULE`]: a control character (a line break included), or more than 80 characters.
pub fn caption_text(value: Option<&str>) -> Result<Option<String>, CmdError> {
    let Some(v) = value else { return Ok(None) };
    // A typed `\n` (backslash, n) is a line break, as is a real one.
    let v = v.replace("\\n", "\n").replace("\r\n", "\n");
    if v.chars().any(|c| c.is_control() && c != '\n') {
        return Err(CmdError::refused(CAPTION_RULE));
    }
    let t = v.split('\n').map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>().join("\n");
    if t.is_empty() {
        return Ok(None);
    }
    if t.chars().count() > MAX_CAPTION_CHARS {
        return Err(CmdError::refused(CAPTION_RULE));
    }
    Ok(Some(t))
}

// ---------------------------------------------------------------- reading

/// The other end Go to Reference goes to from arrow `source`: `target` when it
/// is one, else the one after `last` (the place it went to last time) in sorted order, wrapping,
/// else the first.
pub fn goto(doc: &Document, source: RepresentationId, target: Option<RepresentationId>, last: Option<(PageId, Pt)>) -> Option<RepresentationId> {
    let ends = other_ends(doc, source);
    if let Some(t) = target {
        return ends.iter().any(|e| e.rep == t).then_some(t);
    }
    let at = |e: &End| doc.representations().get(&e.rep).and_then(|r| crate::references::devices::classify::anchor(doc, r));
    let i = last.and_then(|(page, p)| ends.iter().position(|e| e.page == page && at(e).is_some_and(|a| a.x == p.x && a.y == p.y)));
    let next = match i {
        Some(i) => ends.get(i.saturating_add(1)).or_else(|| ends.first()),
        None => ends.first(),
    };
    next.map(|e| e.rep)
}

/// One other end in words: `102-C-2  page 102 "Supply"`.
pub(crate) fn end_words(doc: &Document, e: &End) -> String {
    format!("{}  {}", e.text, crate::references::cables::page_words(doc, e.page))
}

/// The other ends of arrow `rep`, each with its words: what Go to reference offers when there are several.
pub fn end_choices(doc: &Document, rep: RepresentationId) -> Vec<(String, RepresentationId)> {
    other_ends(doc, rep).into_iter().map(|e| (end_words(doc, &e), e.rep)).collect()
}

/// Hover lines for arrow `rep` of continuation `c`.
pub fn hover_lines(doc: &Document, c: AidId, rep: RepresentationId) -> Vec<crate::hover::HoverLine> {
    let mut lines = Vec::new();
    if let Some(cap) = caption_of(doc, c) {
        lines.push(format!("Caption: {cap}"));
    }
    if let Some(d) = description_of(doc, rep) {
        lines.push(d.to_string());
    }
    let name = display_name(doc, c);
    let ends = other_ends(doc, rep);
    lines.push(match ends.len() {
        0 => format!("Reference {name}: no other end"),
        1 => format!("Reference {name}: 1 other end"),
        n => format!("Reference {name}: {n} other ends"),
    });
    lines.extend(ends.iter().take(HOVER_ENDS).map(|e| format!("  {}", end_words(doc, e))));
    if ends.len() > HOVER_ENDS {
        lines.push(format!("  +{} more", ends.len() - HOVER_ENDS));
    }
    lines.into_iter().map(crate::hover::HoverLine::from).collect()
}

/// Whether a wire on arrow `a` (pointing `direction`) leaves its point the way the arrow points: it
/// lands on the tip, or on the tail and runs on under the arrow.
fn wire_runs_along(doc: &Document, a: AidId, direction: Direction) -> bool {
    let u = direction.unit();
    doc.connection_points_of(a).any(|(t, p)| {
        if p.key.as_ref() == Some(&ecad_model::PointKey::def("2")) && doc.routes_at(t).next().is_some() {
            return true;
        }
        doc.routes_at(t).filter_map(|r| doc.routes().get(&r)).any(|route| {
            let n = route.points.len();
            route.ends.iter().enumerate().filter(|(_, e)| e.point() == Some(t)).any(|(i, _)| {
                let (at, next) = if i == 0 {
                    (route.points.first(), route.points.get(1))
                } else {
                    (n.checked_sub(1).and_then(|k| route.points.get(k)), n.checked_sub(2).and_then(|k| route.points.get(k)))
                };
                at.zip(next).is_some_and(|(a, b)| (b.x - a.x) * u.x + (b.y - a.y) * u.y > 1e-9)
            })
        })
    })
}

// ---------------------------------------------------------------- an arrow's two places to land

/// Where on its arrow a wire lands: the tail (the arrow points away from the wire) or the tip (it points onto it).
fn place_word(doc: &Document, t: ecad_model::ConnectionPointId) -> &'static str {
    if doc.connection_points().get(&t).and_then(|x| x.key.as_ref()) == Some(&ecad_model::PointKey::def("2")) { "tip" } else { "tail" }
}

/// Another place of the arrow that point `t` belongs to that already has a wire, when `t` is a continuation's point.
/// An arrow's tail and tip are two places to land one point: a wire lands on one of them, never both.
pub(crate) fn other_place_wired(doc: &Document, t: ecad_model::ConnectionPointId) -> Option<ecad_model::ConnectionPointId> {
    let aid = doc.connection_points().get(&t)?.owner.aid()?;
    doc.connection_points_of(aid).map(|(p, _)| p).find(|p| *p != t && doc.routes_at(*p).next().is_some())
}

/// The refusal for landing a wire on point `t` of an arrow whose other place has a wire, in words.
pub fn second_landing(doc: &Document, t: ecad_model::ConnectionPointId) -> Option<CmdError> {
    let other = other_place_wired(doc, t)?;
    Some(CmdError::refused(format!(
        "That arrow already has a wire on its {}; a wire lands on the {} or the {} of an arrow, never both. Move the wire there, or place another arrow.",
        place_word(doc, other),
        place_word(doc, other),
        place_word(doc, t)
    )))
}

// ---------------------------------------------------------------- an arrow's symbol

/// A symbol a continuation arrow can be drawn with: a built-in starter or a project symbol of the type References (a
/// definition with the arrow's two points: its tail at the origin and its tip on the negative y axis, two places to land one point).
#[derive(Debug, Clone, Copy)]
pub enum ArrowSymbol {
    Starter(&'static crate::symbols::Starter),
    /// An embedded project definition that passed [`check_arrow_definition`].
    Project(ecad_model::DefinitionId),
}

/// The word that picks the project's own choice of continuation symbol (`continuation.symbol`).
pub const PROJECT_CHOICE: &str = "continuation";
/// The word that picks the built-in open-head arrow whatever the project's choice.
pub const OPEN_HEAD: &str = "continuation_open";

/// Whether `def` can draw a continuation arrow: its type says it is one, and [`check_arrow_points`].
///
/// # Errors
/// The way it falls short, in words.
pub fn check_arrow_definition(def: &ecad_model::Definition) -> Result<(), CmdError> {
    if def.defaults.family != Some(ecad_model::SymbolFamily::References) {
        return Err(CmdError::refused(format!("{} is no reference arrow's symbol: its type is not References.", def.name)));
    }
    check_arrow_points(&def.connection_points)
}

/// Whether `points` are an arrow's: exactly two, `1` (the tail) at the origin and `2` (the tip) on the negative y axis.
///
/// # Errors
/// The way they fall short, in words.
pub fn check_arrow_points(points: &[ecad_model::ConnectionPointDef]) -> Result<(), CmdError> {
    let at = |k: &str| points.iter().find(|p| p.key == ecad_model::PointKey::def(k)).map(|p| p.at);
    let ok = points.len() == 2
        && at("1").is_some_and(|p| p.x.abs() < 1e-9 && p.y.abs() < 1e-9)
        && at("2").is_some_and(|p| p.x.abs() < 1e-9 && p.y < -1e-9);
    if ok {
        Ok(())
    } else {
        Err(CmdError::refused(
            "A reference arrow's symbol has two connection points: `1`, the tail, at the origin, and `2`, the tip, straight below it.",
        ))
    }
}

/// The symbol `key` names for an arrow: `continuation` is the project's choice (`continuation.symbol`), `continuation_open`,
/// `continuation_filled` and `continuation_hexagon` the built-in ones, else a project symbol's key.
///
/// # Errors
/// A key that is no continuation symbol, in words.
pub fn arrow_symbol(doc: &Document, key: &str) -> Result<ArrowSymbol, CmdError> {
    let starter = |k: crate::symbols::StarterKey| ArrowSymbol::Starter(crate::symbols::catalogue::starter(k));
    let key = key.trim();
    if key.eq_ignore_ascii_case(PROJECT_CHOICE) {
        let chosen = ecad_model::registry::resolve(doc, &crate::defaults::continuations::SYMBOL, ecad_model::registry::Scope::project()).text();
        let chosen = chosen.trim();
        // A choice that no longer names a symbol falls back to the open head.
        return Ok(if chosen.is_empty() || chosen.eq_ignore_ascii_case(PROJECT_CHOICE) {
            starter(crate::symbols::StarterKey::Continuation)
        } else {
            arrow_symbol(doc, chosen).unwrap_or_else(|_| starter(crate::symbols::StarterKey::Continuation))
        });
    }
    if let Some((_, k)) = built_in_arrows().find(|(word, _)| word.eq_ignore_ascii_case(key)) {
        return Ok(starter(k));
    }
    let v = crate::symbols::project::project_by_key(doc, key).ok_or_else(|| {
        CmdError::refused(format!(
            "`{key}` is no reference arrow's symbol: use continuation, continuation_open, continuation_filled, continuation_hexagon or a project symbol of the type References."
        ))
    })?;
    check_arrow_definition(v.def)?;
    Ok(ArrowSymbol::Project(v.id))
}

/// The word or key that picks what `def` draws: a built-in arrow's word, or a project symbol's key.
fn picked_by(def: &ecad_model::Definition) -> Option<String> {
    match crate::symbols::catalogue::of_definition(def) {
        Some(s) => built_in_arrows().find(|(_, k)| *k == s.key).map(|(word, _)| word.to_string()),
        None => def.defaults.key.as_ref().map(|k| k.as_str().to_string()),
    }
}

/// The word or key of the symbol new arrows are drawn with where `asked` says nothing, or names a symbol there is no more: the
/// project's choice.
pub fn symbol_or_projects(doc: &Document, asked: Option<&str>) -> String {
    let symbol = asked.and_then(|k| arrow_symbol(doc, k).ok()).or_else(|| arrow_symbol(doc, PROJECT_CHOICE).ok());
    let def = symbol.and_then(|s| arrow_definition(doc, s).ok());
    def.and_then(picked_by).unwrap_or_else(|| OPEN_HEAD.to_string())
}

/// The word or key of the symbol arrow `aid` is drawn with.
pub fn symbol_of(doc: &Document, aid: AidId) -> Option<String> {
    let (_, r) = doc.representations_of(Subject::Aid(aid)).find(|(_, r)| r.form == Form::Symbol)?;
    picked_by(crate::devices::tags::rep_definition(doc, r)?.0)
}

/// The built-in arrows, each with the word that picks it.
pub fn built_in_arrows() -> impl Iterator<Item = (&'static str, crate::symbols::StarterKey)> {
    let arrows = crate::symbols::catalogue::STARTERS.iter().map(|s| s.key).filter(|k| k.is_continuation());
    // The open one's own key stands for the project's choice.
    arrows.map(|k| (if k == crate::symbols::StarterKey::Continuation { OPEN_HEAD } else { ecad_model::Word::word(k) }, k))
}

/// Every symbol an arrow of this project can be drawn with, each one's name and key: the built-in ones, then the project's own.
pub fn arrow_symbols(doc: &Document) -> Vec<(String, String)> {
    let built_in = built_in_arrows().map(|(word, k)| (crate::symbols::catalogue::starter(k).name.to_string(), word.to_string()));
    built_in.chain(project_arrow_symbols(doc)).collect()
}

/// The project's own symbols an arrow can be drawn with: each one's name and key, by name.
fn project_arrow_symbols(doc: &Document) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = crate::symbols::project::project_symbols(doc)
        .into_iter()
        .filter(|v| check_arrow_definition(v.def).is_ok())
        .filter_map(|v| Some((v.def.name.to_string(), v.key()?.to_string())))
        .collect();
    out.sort();
    out
}

/// Whether `key` could name an arrow's symbol (so `place` takes it as an arrow rather than a device symbol).
pub fn names_an_arrow_symbol(doc: &Document, key: &str) -> bool {
    let k = key.trim();
    k.eq_ignore_ascii_case(PROJECT_CHOICE)
        || built_in_arrows().any(|(word, _)| word.eq_ignore_ascii_case(k))
        || crate::symbols::project::project_by_key(doc, k).is_some_and(|v| check_arrow_definition(v.def).is_ok())
}

/// What arrow symbol `symbol` draws.
///
/// # Errors
/// It is in the project no more, or the starter cannot be built (never expected).
pub fn arrow_definition(doc: &Document, symbol: ArrowSymbol) -> Result<&ecad_model::Definition, CmdError> {
    match symbol {
        ArrowSymbol::Project(id) => doc.definitions().get(&id).ok_or(CmdError::refused(NO_SUCH_ARROW)),
        ArrowSymbol::Starter(s) => Ok(s.definition()?),
    }
}

/// The op that draws `item`, the symbol of arrow `aid` in representation `rep`, with definition `id` (`new`). Its end on the wire
/// stays where it is: the tip of one that points into its wire, else the tail. `None` when it is drawn so already.
pub(crate) fn redrawn(
    doc: &Document, aid: AidId, rep: RepresentationId, item: ecad_model::ItemId, id: ecad_model::DefinitionId, new: &ecad_model::Definition,
) -> Option<Op> {
    let before = doc.items().get(&item)?;
    let ecad_model::ItemKind::Symbol(inst) = &before.kind else { return None };
    if inst.definition == id {
        return None;
    }
    let old = doc.definitions().get(&inst.definition)?;
    let tip = ecad_model::PointKey::def("2");
    let wired =
        |on_tip: bool| doc.connection_points_of(aid).any(|(t, p)| (p.key.as_ref() == Some(&tip)) == on_tip && doc.routes_at(t).next().is_some());
    let into = matches!(doc.aids().get(&aid), Some(Aid::Continuation { direction: Some(ecad_model::objects::aid::ReferenceDirection::From), .. }));
    let mut placement = inst.placement;
    if arrow(doc, rep).is_some() && (wired(true) || into && !wired(false)) {
        let (was, now) = (placement.apply(tip_local(old)), placement.apply(tip_local(new)));
        placement.origin = Pt::new(placement.origin.x + was.x - now.x, placement.origin.y + was.y - now.y);
    }
    let kind = ecad_model::ItemKind::Symbol(ecad_model::SymbolInstance { definition: id, placement });
    Some(Op::ModifyItem { id: item, before: before.clone(), after: ecad_model::Item { kind, ..before.clone() } })
}

/// The ops that draw every symbol representation of arrow `aid` with `symbol`: the definition embedded when the
/// project lacks it, and each of the arrow's symbol items given it. The aid, its points, its landing and its name stay.
/// Empty when it is drawn so already.
///
/// # Errors
/// No such arrow, or a symbol that cannot be drawn.
pub fn switch_ops(doc: &Document, ids: &mut ecad_model::IdAllocator, aid: AidId, symbol: ArrowSymbol) -> Result<Vec<Op>, CmdError> {
    if continuation(doc, aid).is_none() {
        return Err(CmdError::refused(NO_SUCH_ARROW));
    }
    let mut ops = Vec::new();
    let def = match symbol {
        ArrowSymbol::Project(id) => id,
        ArrowSymbol::Starter(s) => match crate::symbols::catalogue::embedded(doc, s) {
            Some(d) => d,
            None => {
                let d: ecad_model::DefinitionId = ids.fresh();
                ops.push(Op::EmbedDefinition { id: d, definition: s.definition()?.clone() });
                d
            }
        },
    };
    let drawn = arrow_definition(doc, symbol)?;
    let mut changed = false;
    for (rid, r) in doc.representations_of(Subject::Aid(aid)).filter(|(_, r)| r.form == Form::Symbol) {
        let Some(&item_id) = r.items.first() else { continue };
        if let Some(op) = redrawn(doc, aid, rid, item_id, def, drawn) {
            ops.push(op);
            changed = true;
        }
    }
    Ok(if changed { ops } else { Vec::new() })
}

#[cfg(test)]
mod tests {
    use super::*;
    use ecad_model::geometry::units::{Degrees, Radians};

    #[test]
    fn the_caption_rule() {
        assert_eq!(caption_text(Some("  TO CONTROL SUPPLY ")).unwrap().as_deref(), Some("TO CONTROL SUPPLY"));
        assert_eq!(caption_text(Some("   ")).unwrap(), None);
        assert_eq!(caption_text(None).unwrap(), None);
        assert_eq!(caption_text(Some("A\nB")).unwrap().as_deref(), Some("A\nB"));
        assert_eq!(caption_text(Some("A\\nB")).unwrap().as_deref(), Some("A\nB"), "a typed \\n is a break");
        assert_eq!(caption_text(Some("A\u{7}B")).unwrap_err().to_string(), CAPTION_RULE);
        assert_eq!(caption_text(Some(&"x".repeat(81))).unwrap_err().to_string(), CAPTION_RULE);
        assert!(caption_text(Some(&"x".repeat(80))).is_ok());
        assert!(caption_text(Some(&"x".repeat(10_000))).is_err());
    }

    #[test]
    fn the_directions() {
        let at =
            |deg: f64, mirror: bool| direction(&Placement { origin: Pt::new(10.0, 10.0), rotation: Radians::from(Degrees(deg)), mirror, scale: 1.0 });
        assert_eq!(at(0.0, false), Some(Direction::Down));
        assert_eq!(at(180.0, false), Some(Direction::Up));
        assert_eq!(at(90.0, false), Some(Direction::Right));
        assert_eq!(at(270.0, false), Some(Direction::Left));
        assert_eq!(direction(&Placement { origin: Pt::new(0.0, 0.0), rotation: Radians(0.0), mirror: false, scale: 0.0 }), None);
    }

    #[test]
    fn the_text_lists_three_then_more() {
        let page = PageId(1);
        let end = |n: u128, t: &str| End { rep: RepresentationId(n), page, key: None, text: t.into() };
        let ends = vec![end(1, "1-A-1"), end(2, "2-A-1"), end(3, "3-A-1"), end(4, "4-A-1"), end(5, "5-A-1")];
        assert_eq!(text_for(&ends, RepresentationId(1), true, 3), "2-A-1, 3-A-1, 4-A-1, +1");
        assert_eq!(text_for(&ends, RepresentationId(9), false, 1), "1-A-1, +4");
        assert_eq!(text_for(&ends[..1], RepresentationId(1), true, 3), "");
    }
}
