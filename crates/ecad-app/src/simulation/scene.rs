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
use ecad_engine::simulation::things::Reading;
use ecad_engine::simulation::{Picture, Trial};
use ecad_model::palette::{Color, Sheet};
use ecad_model::{PageId, PotentialId, Pt, RepresentationId};
use ecad_simulation::model::{Part, Thing};
use ecad_simulation::names::PositionNames;
use ecad_simulation::page::{Box2, Channel, Conductors, Cut, Symbol};
use ecad_simulation::run::State;
use ecad_simulation::solve::Flow;
use ecad_text_macros::tr;
use ecad_widgets::tokens::hue::{self, Hue};

use super::paint::{cut_mm, own_channels};
use super::slider::{self, Handle, Place, Slider};
use super::words;
use crate::plc_link::marks;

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
/// From the point of a channel to its value, and how many places further out are tried.
const FROM_CHANNEL: f64 = 1.6;
const CHANNEL_PLACES: i32 = 12;
/// How far a figure goes along its line for a free place, each time.
const ALONG: f64 = 4.0;
/// Under this a line has no voltage.
const NO_VOLTS: f64 = 0.5;
/// Two ends of lines that are one.
const GRID: f64 = 20.0;
/// How far a curve may be from the straight pieces it is taken for, in millimetres.
const CURVE: f64 = 0.2;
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
    /// What is given or read. `true`: a person says what it reads.
    Value(bool),
    Error,
}

/// What a symbol, or a channel of one at its point, says beside it.
#[derive(Debug, Clone, PartialEq)]
struct Says {
    rep: RepresentationId,
    channel: Option<Pt>,
    tone: Tone,
    text: String,
}

/// Where a wire is cut: the place, and where its mark stands, which is beside it where a text is in the way.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct CutMark {
    pub(crate) at: Pt,
    pub(crate) mark: Pt,
}

/// What a scene was made of.
#[derive(Clone)]
struct Key {
    page: PageId,
    drawing: (u64, u64),
    conductors: Arc<Conductors>,
    notes: Vec<Says>,
    handles: Vec<Handle>,
    plc: Vec<marks::Wanted>,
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
    pub(crate) beside: &'a Beside,
    /// What a slider sets, where the page is near enough for one.
    pub(super) handles: &'a [Handle],
    /// What the channels are in the PLC the trial is joined to.
    pub(crate) plc: &'a [marks::Wanted],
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
    pub(crate) cuts: Vec<CutMark>,
    pub(crate) sliders: Vec<Slider>,
    pub(crate) plc: Vec<marks::Placed>,
}

fn cell(p: Pt) -> (i64, i64) {
    ((p.x * GRID).round() as i64, (p.y * GRID).round() as i64)
}

impl Scene {
    /// Whether it still shows what is `given`.
    fn holds(&self, given: &Given<'_>, notes: &[Says]) -> bool {
        let k = &self.key;
        Arc::ptr_eq(&k.conductors, &given.picture.conductors)
            && k.page == given.page
            && k.drawing == (given.drawing.1, given.drawing.2)
            && k.sheet == given.sheet.word
            && k.shows == [given.potentials, given.figures]
            && (k.scale - given.scale).abs() < f64::EPSILON * given.scale.abs()
            && k.notes == notes
            && k.handles == given.handles
            && k.plc == given.plc
    }

    /// `was`, or a new one where something changed.
    pub(crate) fn of(was: Option<Scene>, given: &Given<'_>) -> Scene {
        let said = said(&given.picture.symbols, given.beside);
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
        let (notes, cuts, sliders, plc) = notes(given, &said, single);
        let key = Key {
            page: given.page,
            drawing: (given.drawing.1, given.drawing.2),
            conductors: given.picture.conductors.clone(),
            notes: said,
            handles: given.handles.to_vec(),
            plc: given.plc.to_vec(),
            scale: given.scale,
            sheet: given.sheet.word,
            shows: [given.potentials, given.figures],
        };
        Scene { key, live, ends, notes, cuts, sliders, plc }
    }

    /// The page it is of.
    pub(crate) fn page(&self) -> PageId {
        self.key.page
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

/// What the parts of a page say beside their symbols that is no volts and no amps: a speed, the time that is left, a position, a value.
pub(crate) type Beside = BTreeMap<Part, (Tone, String)>;

/// What those of `symbols` that have something to say do say now.
pub(crate) fn beside(t: &Trial, symbols: &[Symbol]) -> Beside {
    let of = |s: &Symbol| {
        s.text.as_ref()?;
        Some((
            s.part,
            match t.reading(Thing::Part(s.part))? {
                Reading::Device { time: Some(time), .. } => (Tone::State, tr!("simulation.state.left", seconds = words::left(&time))),
                Reading::Value { beyond: Some(beyond), .. } => (Tone::Error, words::beyond(&beyond)),
                Reading::Value { value, .. } => (if value.is.is_some() { Tone::State } else { Tone::Value(false) }, words::value(&value)),
                Reading::Device { positions, .. } => (Tone::State, words::state(s.state, &positions)),
                Reading::Channel { .. } | Reading::Wire { .. } | Reading::Mains { .. } => (Tone::State, words::state(s.state, &PositionNames::NONE)),
            },
        ))
    };
    symbols.iter().filter_map(of).collect()
}

/// What each symbol, and each analogue channel, says in words beside it.
fn said(symbols: &[Symbol], beside: &Beside) -> Vec<Says> {
    let of = |s: &Symbol| {
        let says = |tone: Tone, text: String| Some(Says { rep: s.rep, channel: None, tone, text });
        if s.flashes || s.state == State::Jammed {
            return says(Tone::Error, words::state(s.state, &PositionNames::NONE));
        }
        let (tone, text) = beside.get(&s.part)?;
        says(*tone, text.clone())
    };
    let channels = symbols.iter().flat_map(|s| {
        let of = |c: &Channel| {
            let value = c.text.as_ref()?;
            if let Some(beyond) = &c.beyond {
                return Some(Says { rep: s.rep, channel: Some(c.at), tone: Tone::Error, text: words::beyond(beyond) });
            }
            let text = if c.on { value.clone() } else { tr!("simulation.state.no_value").to_string() };
            Some(Says { rep: s.rep, channel: Some(c.at), tone: Tone::Value(c.forced), text })
        };
        own_channels(s).filter_map(of)
    });
    channels.chain(symbols.iter().filter_map(of)).collect()
}

/// What a note must not cover.
pub(crate) struct Room {
    pub(crate) taken: Vec<Box2>,
    legs: Vec<[Pt; 2]>,
}

pub(crate) fn boxed(at: Pt, size: [f64; 2]) -> Box2 {
    Box2 { lo: Pt::new(at.x - size[0] / 2.0, at.y - size[1] / 2.0), hi: Pt::new(at.x + size[0] / 2.0, at.y + size[1] / 2.0) }
}

fn meet(a: &Box2, b: &Box2) -> bool {
    a.lo.x < b.hi.x && a.hi.x > b.lo.x && a.lo.y < b.hi.y && a.hi.y > b.lo.y
}

impl Room {
    pub(crate) fn is_free(&self, b: &Box2) -> bool {
        let meets = |o: &Box2| meet(b, o);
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

    /// Room with `taken` in it, and no lines yet.
    pub(crate) fn of(taken: Vec<Box2>) -> Room {
        Room { taken, legs: Vec::new() }
    }

    /// The lines that nothing may cover from now on.
    pub(crate) fn lines_are(&mut self, lines: Vec<[Pt; 2]>) {
        self.legs = lines;
    }

    /// [`Room::take`], with the box it took.
    pub(crate) fn take_box(&mut self, size: [f64; 2], places: impl IntoIterator<Item = Pt>) -> Option<Box2> {
        self.take(size, places).map(|at| boxed(at, size))
    }
}

/// Where the value of a channel can stand whose point is at `at`: beside its wire, further and further from the card.
fn beside_channel(at: Pt, [w, h]: [f64; 2]) -> impl Iterator<Item = Pt> {
    let out = (0..CHANNEL_PLACES).map(move |n| FROM_CHANNEL + h / 2.0 + f64::from(n) * h / 2.0);
    out.flat_map(move |d| {
        let side = BESIDE + w / 2.0;
        [(side, d), (-side, d), (side, -d), (-side, -d)].map(|(x, y)| Pt::new(at.x + x, at.y + y))
    })
}

/// Where the mark of `cut` stands: on its line, else beside it, so that it covers no text.
fn cut_mark(cut: &Cut, given: &Given<'_>, room: &mut Room) -> CutMark {
    let r = cut_mm(given.scale);
    let lines = &given.picture.conductors.lines;
    let near = |l: &&ecad_simulation::page::Line| l.wires.contains(&cut.wire) || l.cut;
    let legs = lines.iter().filter(near).flat_map(|l| l.points.iter().zip(l.points.iter().skip(1)));
    let of = legs.min_by(|a, b| {
        let far = |(p, q): &(&Pt, &Pt)| ecad_model::geometry::geom::nearest_on_segment(cut.at, **p, **q).dist(cut.at);
        far(a).total_cmp(&far(b))
    });
    let upright = of.is_none_or(|(p, q)| (p.x - q.x).abs() < (p.y - q.y).abs());
    let aside = r + BESIDE;
    let places = [0.0, aside, -aside].map(|d| if upright { Pt::new(cut.at.x + d, cut.at.y) } else { Pt::new(cut.at.x, cut.at.y + d) });
    let size = [2.0 * r, 2.0 * r];
    let free = places.into_iter().find(|at| {
        let own = boxed(*at, size);
        !room.taken.iter().any(|b| meet(&own, b))
    });
    let mark = free.unwrap_or(cut.at);
    room.taken.push(boxed(mark, size));
    CutMark { at: cut.at, mark }
}

/// Where the sliders stand, each with its value. They come before all else that finds itself room, so that they stay where they are.
fn sliders(given: &Given<'_>, said: &[Says], room: &mut Room) -> (Vec<Slider>, Vec<Note>) {
    let mut placed: Vec<(&Handle, Pt)> = Vec::new();
    for of in given.handles {
        if let Place::Dot(at) = of.place {
            room.taken.push(slider::track(at));
            placed.push((of, at));
        }
    }
    for of in given.handles {
        let Place::Beside(rep) = of.place else { continue };
        let Some(symbol) = given.picture.symbols.iter().find(|s| s.rep == rep) else { continue };
        let at = slider::beside_symbol(&symbol.at).into_iter().find(|at| room.is_free(&slider::track(*at)));
        if let Some(at) = at {
            room.taken.push(slider::track(at));
            placed.push((of, at));
        }
    }
    let (mut out, mut notes) = (Vec::new(), Vec::new());
    for (of, at) in placed {
        let own = said.iter().find(|says| of.says(says));
        let place = slider::place_label(at, &of.takes, room, given.measure);
        let label = own.zip(place).map(|(says, place)| (place.of(&says.text, given.measure), says.tone));
        if let Some(((text, b), tone)) = &label {
            notes.push(Note { at: Pt::new(f64::midpoint(b.lo.x, b.hi.x), f64::midpoint(b.lo.y, b.hi.y)), text: text.clone(), tone: *tone });
        }
        out.push(Slider { of: of.clone(), at, label: label.map(|(label, _)| label) });
    }
    (out, notes)
}

impl Handle {
    /// Whether what `says` says is the value it sets.
    fn says(&self, says: &Says) -> bool {
        match self.place {
            Place::Dot(at) => says.channel == Some(at),
            Place::Beside(rep) => says.channel.is_none() && says.rep == rep,
        }
    }
}

/// The straight pieces of all that is drawn on a page but its texts.
fn drawn_lines(drawing: &Drawing) -> Vec<[Pt; 2]> {
    let (mut lines, mut areas) = (Vec::new(), Vec::new());
    let shapes = drawing.model.iter().filter(|e| e.kind.text().is_none());
    shapes.flat_map(|e| e.kind.prims()).for_each(|piece| piece.trace(CURVE, &mut lines, &mut areas));
    let all = lines.iter().chain(&areas);
    let pieces = all.flat_map(|points| points.iter().zip(points.iter().skip(1)));
    pieces.map(|(a, b)| [Pt::new(a.x, a.y), Pt::new(b.x, b.y)]).collect()
}

fn notes(given: &Given<'_>, said: &[Says], single: Color) -> (Vec<Note>, Vec<CutMark>, Vec<Slider>, Vec<marks::Placed>) {
    let drawing = given.drawing.0;
    let texts = drawing.model.iter().filter(|e| e.kind.text().is_some()).map(|e| entity_bounds(drawing, e, 0)).filter(|b| !b.is_empty());
    let mut taken: Vec<Box2> = given.picture.symbols.iter().map(|s| s.at).collect();
    let of_symbols = taken.len();
    taken.extend(texts.map(|b| Box2 { lo: Pt::new(b.min.x, b.min.y), hi: Pt::new(b.max.x, b.max.y) }));
    let conductors = &given.picture.conductors;
    let legs = conductors.lines.iter().flat_map(|l| l.points.iter().zip(l.points.iter().skip(1)).map(|(a, b)| [*a, *b])).collect();
    let mut room = Room { taken, legs };
    let (sliders, mut out) = sliders(given, said, &mut room);
    let cuts = conductors.cuts.iter().map(|cut| cut_mark(cut, given, &mut room)).collect();
    let has_slider = |says: &&Says| sliders.iter().any(|slider| slider.of.says(says));
    for Says { rep, channel, tone, text } in said.iter().filter(|says| !has_slider(says)) {
        if let Some(at) = channel {
            let size = (given.measure)(text);
            if let Some(at) = room.take(size, beside_channel(*at, size)) {
                out.push(Note { at, text: text.clone(), tone: *tone });
            }
            continue;
        }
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
    // What the drawing's own values left, before the volts and amps.
    let plc = if given.plc.is_empty() {
        Vec::new()
    } else {
        // They stand on the card, between its lines and its texts.
        marks::place(given.plc, room.taken.get(of_symbols..).unwrap_or_default().to_vec(), &drawn_lines(drawing))
    };
    room.taken.extend(plc.iter().map(|mark| mark.at));
    if !given.figures {
        return (out, cuts, sliders, plc);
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
    (out, cuts, sliders, plc)
}
