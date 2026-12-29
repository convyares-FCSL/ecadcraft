//! A page's picture made ready to paint: its colours, and where its figures and words find room.
//!
//! # Semantics
//! - It is made again only when the picture, the sheet or the zoom changed. A frame between two pictures paints it as it is.
//! - **Colours.** A line potential has the colour its wires are drawn in, where that is one that can be told from ink on this sheet and
//!   from the potentials before it; else the next of a fixed set.
//! - **Room.** A figure or a word stands where it covers no text, no symbol, no other line and none before it. One with no such place
//!   is left out: the drawing goes first, and the words under the pointer have it.
//!
//! Everything is in millimetres of the page. Excluded: what moves from frame to frame ([`super::paint`]).

use std::collections::BTreeMap;
use std::sync::Arc;

use ecad_canvas::doc::{Drawing, entity_bounds};
use ecad_electrical::circuits::simulation::page::{Box2, Conductors, Symbol};
use ecad_electrical::circuits::simulation::run::State;
use ecad_electrical::circuits::simulation::solve::Flow;
use ecad_engine::simulation::Picture;
use ecad_model::palette::{Color, Sheet};
use ecad_model::{PageId, PotentialId, Pt, RepresentationId};
use ecad_widgets::tokens::hue::{self, Hue};

use super::words;

/// The fixed colours, those that are furthest apart first.
const FIXED: [Hue; 7] = [hue::ORANGE, hue::PURPLE, hue::TEAL, hue::BLUE, hue::GREEN, hue::YELLOW, hue::BROWN];
/// What is live where the potentials have no colours of their own.
const LIVE: Hue = hue::ORANGE;
/// How far the strongest and the weakest part of a colour lie apart, at least, for one that is no grey.
const LEAST_CHROMA: u8 = 45;
/// How unlike the sheet, and one another, two colours are at least.
const LEAST_APART: u32 = 130;
const LEAST_BETWEEN: u32 = 105;

/// The room between a line and its figure, in millimetres.
const BESIDE: f64 = 1.0;
/// How far a figure goes along its line for a free place, each time.
const ALONG: f64 = 4.0;
/// Under this a line has no voltage.
const NO_VOLTS: f64 = 0.5;
/// Two ends of lines that are one.
const GRID: f64 = 20.0;
/// As many lines as make a joint.
const MEET: usize = 3;

/// The colour of a hue on `sheet`.
pub(crate) fn on(hue: Hue, sheet: &Sheet) -> Color {
    if sheet.dark { hue.dark } else { hue.light }
}

fn apart(a: Color, b: Color) -> u32 {
    let d = |x: u8, y: u8| u32::from(x.abs_diff(y));
    d(a.r, b.r) + d(a.g, b.g) + d(a.b, b.b)
}

fn is_coloured(c: Color) -> bool {
    c.r.max(c.g).max(c.b) - c.r.min(c.g).min(c.b) >= LEAST_CHROMA
}

/// A colour for each of `lines`: its `own` where that can be told apart, else one of the fixed set.
pub(crate) fn colours(lines: &[PotentialId], own: &BTreeMap<PotentialId, Color>, sheet: &Sheet) -> BTreeMap<PotentialId, Color> {
    let mut out: BTreeMap<PotentialId, Color> = BTreeMap::new();
    for p in lines {
        let clear = |c: &Color| is_coloured(*c) && apart(*c, sheet.sheet) >= LEAST_APART;
        if let Some(c) = own.get(p).copied().filter(clear)
            && out.values().all(|other| apart(*other, c) >= LEAST_BETWEEN)
        {
            out.insert(*p, c);
        }
    }
    let mut next = 0;
    for p in lines {
        if out.contains_key(p) {
            continue;
        }
        let free = FIXED.iter().map(|h| on(*h, sheet)).find(|c| out.values().all(|other| apart(*other, *c) >= LEAST_BETWEEN));
        let c = free.unwrap_or_else(|| {
            next += 1;
            on(FIXED[(next - 1) % FIXED.len()], sheet)
        });
        out.insert(*p, c);
    }
    out
}

/// A live line.
#[derive(Debug, Clone)]
pub(crate) struct Live {
    pub(crate) points: Vec<Pt>,
    pub(crate) colour: Color,
    pub(crate) flow: Option<Flow>,
}

/// Where lines end.
#[derive(Debug, Clone, Copy)]
struct End {
    at: Pt,
    lines: usize,
    live: Option<Color>,
}

/// A box with words in it, by its middle.
#[derive(Debug, Clone)]
pub(crate) struct Note {
    pub(crate) at: Pt,
    pub(crate) text: String,
    pub(crate) tone: Tone,
}

/// What a note is about.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Tone {
    /// Volts and amps, in the colour of their line.
    Figure(Color),
    /// How a device stands: a speed, a time.
    State,
    Error,
}

/// What a scene was made of.
#[derive(Clone)]
struct Key {
    page: PageId,
    drawing: (u64, u64),
    conductors: Arc<Conductors>,
    notes: Vec<(RepresentationId, Tone, String)>,
    scale: f64,
    sheet: &'static str,
    shows: [bool; 2],
}

/// What it is made with beside the picture.
pub(crate) struct Given<'a> {
    pub(crate) page: PageId,
    /// The drawing of the page, with its number and how often it changed.
    pub(crate) drawing: (&'a Drawing, u64, u64),
    pub(crate) picture: &'a Picture,
    pub(crate) colours: &'a BTreeMap<PotentialId, Color>,
    pub(crate) sheet: &'static Sheet,
    pub(crate) potentials: bool,
    pub(crate) figures: bool,
    /// Points of the screen to a millimetre.
    pub(crate) scale: f64,
    /// The width of a text and its height, in millimetres.
    pub(crate) measure: &'a dyn Fn(&str) -> [f64; 2],
}

/// The page as it stands, ready to paint.
#[derive(Clone)]
pub(crate) struct Scene {
    key: Key,
    pub(crate) live: Vec<Live>,
    /// Where lines end: how many, and the colour of those that are live.
    ends: BTreeMap<(i64, i64), End>,
    pub(crate) notes: Vec<Note>,
}

fn cell(p: Pt) -> (i64, i64) {
    ((p.x * GRID).round() as i64, (p.y * GRID).round() as i64)
}

impl Scene {
    /// Whether it still shows what is `given`.
    fn holds(&self, given: &Given<'_>, notes: &[(RepresentationId, Tone, String)]) -> bool {
        let k = &self.key;
        Arc::ptr_eq(&k.conductors, &given.picture.conductors)
            && k.page == given.page
            && k.drawing == (given.drawing.1, given.drawing.2)
            && k.sheet == given.sheet.word
            && k.shows == [given.potentials, given.figures]
            && (k.scale - given.scale).abs() < f64::EPSILON * given.scale.abs()
            && k.notes == notes
    }

    /// `was`, or a new one where something changed.
    pub(crate) fn of(was: Option<Scene>, given: &Given<'_>) -> Scene {
        let said = said(&given.picture.symbols);
        if let Some(was) = was.filter(|w| w.holds(given, &said)) {
            return was;
        }
        let single = on(LIVE, given.sheet);
        let mut live = Vec::new();
        let mut ends: BTreeMap<(i64, i64), End> = BTreeMap::new();
        for line in &given.picture.conductors.lines {
            for p in line.points.first().into_iter().chain(line.points.last()) {
                ends.entry(cell(*p)).or_insert(End { at: *p, lines: 0, live: None }).lines += 1;
            }
        }
        for line in given.picture.conductors.lines.iter().filter(|l| l.live && !l.looped) {
            let of = line.potential.and_then(|p| given.colours.get(&p).copied());
            let colour = of.filter(|_| given.potentials).unwrap_or(single);
            for p in line.points.first().into_iter().chain(line.points.last()) {
                if let Some(end) = ends.get_mut(&cell(*p)) {
                    end.live = Some(colour);
                }
            }
            live.push(Live { points: line.points.clone(), colour, flow: line.flow });
        }
        // What goes back shows its way too, in ink: it has no voltage of its own.
        for line in given.picture.conductors.lines.iter().filter(|l| !l.live && !l.looped && l.flow.is_some()) {
            live.push(Live { points: line.points.clone(), colour: given.sheet.ink_2, flow: line.flow });
        }
        let notes = notes(given, &said, single);
        let key = Key {
            page: given.page,
            drawing: (given.drawing.1, given.drawing.2),
            conductors: given.picture.conductors.clone(),
            notes: said,
            scale: given.scale,
            sheet: given.sheet.word,
            shows: [given.potentials, given.figures],
        };
        Scene { key, live, ends, notes }
    }

    /// The colour of the live line that ends at `p`.
    pub(crate) fn live_at(&self, p: Pt) -> Option<Color> {
        self.ends.get(&cell(p))?.live
    }

    /// Where lines end, and the colour of those that are live. Where dead ones meet, the drawing has its own dot.
    pub(crate) fn ends(&self) -> impl Iterator<Item = (Pt, Option<Color>)> {
        self.ends.values().filter(|e| e.live.is_some() || e.lines < MEET).map(|e| (e.at, e.live))
    }
}

/// What each symbol says in words beside it.
fn said(symbols: &[Symbol]) -> Vec<(RepresentationId, Tone, String)> {
    let of = |s: &Symbol| {
        if s.flashes || s.state == State::Jammed {
            return Some((s.rep, Tone::Error, words::state(s.state)));
        }
        let shows =
            matches!(s.state, State::Turning { .. } | State::At { .. } | State::WaitsForReset | State::WaitsForFeedback | State::WaitsForChannel)
                || s.text.is_some();
        shows.then(|| {
            (s.rep, Tone::State, s.text.clone().filter(|_| !matches!(s.state, State::Turning { .. })).unwrap_or_else(|| words::state(s.state)))
        })
    };
    symbols.iter().filter_map(of).collect()
}

/// What a note must not cover.
struct Room {
    taken: Vec<Box2>,
    legs: Vec<[Pt; 2]>,
}

fn boxed(at: Pt, size: [f64; 2]) -> Box2 {
    Box2 { lo: Pt::new(at.x - size[0] / 2.0, at.y - size[1] / 2.0), hi: Pt::new(at.x + size[0] / 2.0, at.y + size[1] / 2.0) }
}

impl Room {
    fn is_free(&self, b: &Box2) -> bool {
        let meets = |o: &Box2| b.lo.x < o.hi.x && b.hi.x > o.lo.x && b.lo.y < o.hi.y && b.hi.y > o.lo.y;
        // Lines go straight across or up, but for a few: the box round one stands for it.
        let crosses = |[p, q]: &[Pt; 2]| meets(&Box2 { lo: Pt::new(p.x.min(q.x), p.y.min(q.y)), hi: Pt::new(p.x.max(q.x), p.y.max(q.y)) });
        !self.taken.iter().any(meets) && !self.legs.iter().any(crosses)
    }

    /// Takes the first place of `places` that is free for something of `size`.
    fn take(&mut self, size: [f64; 2], places: impl IntoIterator<Item = Pt>) -> Option<Pt> {
        let at = places.into_iter().find(|at| self.is_free(&boxed(*at, size)))?;
        self.taken.push(boxed(at, size));
        Some(at)
    }
}

fn notes(given: &Given<'_>, said: &[(RepresentationId, Tone, String)], single: Color) -> Vec<Note> {
    let drawing = given.drawing.0;
    let texts = drawing.model.iter().filter(|e| e.kind.text().is_some()).map(|e| entity_bounds(drawing, e, 0)).filter(|b| !b.is_empty());
    let mut taken: Vec<Box2> = texts.map(|b| Box2 { lo: Pt::new(b.min.x, b.min.y), hi: Pt::new(b.max.x, b.max.y) }).collect();
    taken.extend(given.picture.symbols.iter().map(|s| s.at));
    let conductors = &given.picture.conductors;
    let legs = conductors.lines.iter().flat_map(|l| l.points.iter().zip(l.points.iter().skip(1)).map(|(a, b)| [*a, *b])).collect();
    let mut room = Room { taken, legs };
    let mut out = Vec::new();
    for (rep, tone, text) in said {
        let Some(symbol) = given.picture.symbols.iter().find(|s| s.rep == *rep) else { continue };
        let size = (given.measure)(text);
        let (b, [w, h]) = (symbol.at, size);
        let (cx, cy) = (f64::midpoint(b.lo.x, b.hi.x), f64::midpoint(b.lo.y, b.hi.y));
        let (right, left) = (b.hi.x + BESIDE + w / 2.0, b.lo.x - BESIDE - w / 2.0);
        let (over, under) = (b.hi.y + BESIDE + h / 2.0, b.lo.y - BESIDE - h / 2.0);
        let low = b.lo.y + h / 2.0;
        let places = [(right, cy), (right, low), (left, low), (left, cy), (cx, under), (cx, over), (right, under), (left, under)];
        if let Some(at) = room.take(size, places.map(|(x, y)| Pt::new(x, y))) {
            out.push(Note { at, text: text.clone(), tone: *tone });
        }
    }
    if !given.figures {
        return out;
    }
    let mut figures: Vec<_> = conductors.figures.iter().collect();
    // Those with little room choose first.
    figures.sort_by(|a, b| a.free.total_cmp(&b.free).then(a.at.x.total_cmp(&b.at.x)));
    // What only goes back has no voltage: its amps stand on the way there.
    for f in figures.into_iter().filter(|f| f.volts >= NO_VOLTS) {
        let text = words::figure(f.volts, f.amps, f.complete);
        let size = (given.measure)(&text);
        let [w, h] = size;
        let long = if f.upright { h } else { w };
        let steps = (((f.free - long) / 2.0 / ALONG).max(0.0)) as i32;
        let along = (0..=steps).flat_map(|n| if n == 0 { vec![0.0] } else { vec![f64::from(n) * ALONG, -f64::from(n) * ALONG] });
        let places = along.flat_map(|d| {
            if f.upright {
                [Pt::new(f.at.x + BESIDE + w / 2.0, f.at.y + d), Pt::new(f.at.x - BESIDE - w / 2.0, f.at.y + d)]
            } else {
                [Pt::new(f.at.x + d, f.at.y + BESIDE + h / 2.0), Pt::new(f.at.x + d, f.at.y - BESIDE - h / 2.0)]
            }
        });
        if let Some(at) = room.take(size, places) {
            let of = conductors.lines.iter().find(|l| l.route == f.route && l.live).and_then(|l| l.potential);
            let colour = of.and_then(|p| given.colours.get(&p).copied()).filter(|_| given.potentials);
            out.push(Note { at, text, tone: Tone::Figure(colour.unwrap_or(single)) });
        }
    }
    out
}
