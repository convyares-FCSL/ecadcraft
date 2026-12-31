//! The marks of the PLC link on the page: at each joined channel the short name of its variable, and at an input the program does not get
//! that it is not matched.
//!
//! # Semantics
//! - A mark stands on the card at the terminal of its channel, else beside the wire there. It covers no text and no line of the drawing, and no
//!   figure. It is never so far away that it could be taken for that of another channel: where its words find no room near by, the sign stands
//!   alone.
//! - Its words have the same size at every zoom, so they find room as a person comes nearer.
//! - Pointing at a mark is pointing at its channel, whose words have the whole name.

use std::collections::BTreeMap;

use ecad_model::Pt;
use ecad_model::palette::Sheet;
use ecad_simulation::model::Thing;
use ecad_simulation::page::{Box2, Symbol};
use ecad_text_macros::tr;
use ecad_widgets::icons;
use ecad_widgets::tokens::{Icon, hue, ui_type};
use eframe::egui::{self, Rect, pos2, vec2};

use super::words::short;
use crate::simulation::paint::{NOTE_PAD, own_channels};
use crate::simulation::scene::{Room, on};
use crate::simulation::slider::on_screen;

/// What a channel is in the PLC.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Mark {
    /// The whole name of its variable.
    Joined(String),
    /// Why the program does not get it.
    NotMatched(String),
}

/// A mark that belongs on the page shown.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Wanted {
    pub(crate) thing: Thing,
    /// The point of its channel, and from there the way into the card.
    at: Pt,
    into: Into,
    words: String,
    /// The room its words take, in millimetres.
    size: [f64; 2],
    is_joined: bool,
}

/// The way from the terminal of a channel into its card.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Into {
    /// Up or down: 1 or -1.
    Upright(f64),
    /// To the right or to the left.
    Across(f64),
}

impl Into {
    /// The point lies on the edge of the symbol that has it.
    fn of(at: Pt, symbol: &Box2) -> Into {
        let (dx, dy) = (f64::midpoint(symbol.lo.x, symbol.hi.x) - at.x, f64::midpoint(symbol.lo.y, symbol.hi.y) - at.y);
        let [wide, high] = [symbol.hi.x - symbol.lo.x, symbol.hi.y - symbol.lo.y].map(|side| side.max(f64::EPSILON));
        if (dy / high).abs() >= (dx / wide).abs() { Into::Upright(dy.signum()) } else { Into::Across(dx.signum()) }
    }

    /// `along` into the card and `beside` it, from `at`.
    fn from(self, at: Pt, along: f64, beside: f64) -> Pt {
        match self {
            Into::Upright(way) => Pt::new(at.x + beside, at.y + way * along),
            Into::Across(way) => Pt::new(at.x + way * along, at.y + beside),
        }
    }

    /// How long something of `size` is along the way, and how wide beside it.
    fn turned(self, [w, h]: [f64; 2]) -> [f64; 2] {
        if let Into::Upright(_) = self { [h, w] } else { [w, h] }
    }
}

/// A mark with its place on the page.
#[derive(Debug, Clone)]
pub(crate) struct Placed {
    pub(crate) thing: Thing,
    pub(crate) at: Box2,
    /// `None`: there was no room for them.
    words: Option<String>,
    is_joined: bool,
}

/// From the terminal to a mark, and from one place that is tried to the next, in millimetres.
const FROM_DOT: f64 = 1.8;
const NEXT: f64 = 0.8;
/// How many places are tried on the card, and beside the wire.
const ON_CARD: i32 = 18;
const AT_WIRE: i32 = 6;
/// Lines further from the terminal than this are in no mark's way.
const REACH: f64 = 45.0;

/// The words of a mark, the same size at every zoom.
fn font(ctx: &egui::Context) -> egui::FontId {
    ecad_widgets::fonts::font(ctx, ui_type::SMALL)
}

/// The marks of what `symbols` draw, on a page with `scale` points of the screen to a millimetre.
pub(crate) fn wanted(marks: &BTreeMap<Thing, Mark>, symbols: &[Symbol], painter: &egui::Painter, scale: f64) -> Vec<Wanted> {
    if marks.is_empty() {
        return Vec::new();
    }
    let channels = symbols.iter().flat_map(|s| own_channels(s).map(move |c| (s, c)));
    let of = channels.filter_map(|(symbol, c)| {
        let thing = if c.output { Thing::Output(symbol.part, c.number) } else { Thing::Input(symbol.part, c.number) };
        let (words, is_joined) = match marks.get(&thing)? {
            Mark::Joined(variable) => (short(variable).to_owned(), true),
            Mark::NotMatched(_) => (tr!("simulation.plc.mark.not_matched").to_owned(), false),
        };
        let size = painter.layout_no_wrap(words.clone(), font(painter.ctx()), egui::Color32::PLACEHOLDER).size() + 2.0 * NOTE_PAD;
        let size = [f64::from(size.x) / scale, f64::from(size.y) / scale];
        Some(Wanted { thing, at: c.at, into: Into::of(c.at, &symbol.at), words, size, is_joined })
    });
    of.collect()
}

/// Finds each of `wanted` its place among the `lines` of the drawing and what is `taken`: the texts, and what the trial itself shows.
pub(crate) fn place(wanted: &[Wanted], taken: Vec<Box2>, lines: &[[Pt; 2]]) -> Vec<Placed> {
    let mut room = Room::of(taken);
    let of = wanted.iter().filter_map(|mark| {
        let is_near = |line: &&[Pt; 2]| line.iter().any(|end| end.dist(mark.at) <= REACH);
        room.lines_are(lines.iter().filter(is_near).copied().collect());
        let [w, h] = mark.size;
        let placed = |at: Box2, words| Placed { thing: mark.thing, at, words, is_joined: mark.is_joined };
        // The sign is a square before the words.
        let whole = [w + h, h];
        let [long, wide] = mark.into.turned(whole);
        let on_card = (0..ON_CARD).map(|n| mark.into.from(mark.at, FROM_DOT + long / 2.0 + f64::from(n) * NEXT, 0.0));
        let at_wire = (0..AT_WIRE).map(|n| mark.into.from(mark.at, -(FROM_DOT + long / 2.0 + f64::from(n) * NEXT), 1.0 + wide / 2.0));
        if let Some(at) = room.take_box(whole, on_card.chain(at_wire)) {
            return Some(placed(at, Some(mark.words.clone())));
        }
        let beside = FROM_DOT + h / 2.0;
        let alone = [(1.0, 0.0), (1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0), (0.0, 1.0), (1.0, 2.0), (-1.0, 2.0), (0.0, 2.0)];
        let places = alone.map(|(side, along)| mark.into.from(mark.at, along * beside, side * beside));
        let at = room.take_box([h, h], places).or_else(|| {
            // Over a line rather than nowhere, and over a text never.
            room.lines_are(Vec::new());
            room.take_box([h, h], places)
        });
        at.map(|at| placed(at, None))
    });
    of.collect()
}

/// Paints them.
pub(crate) fn paint(p: &egui::Painter, xf: &ecad_canvas::view::canvas::Xf, sheet: &Sheet, marks: &[Placed]) {
    let font = font(p.ctx());
    for mark in marks {
        let rect = on_screen(&mark.at, xf);
        let ink = ecad_widgets::color(on(if mark.is_joined { hue::BLUE } else { hue::ORANGE }, sheet));
        let sign = Rect::from_min_size(rect.min, vec2(rect.height(), rect.height())).shrink(NOTE_PAD.y);
        if mark.is_joined {
            icons::paint(p, sign, Icon::Connect, ink);
        } else {
            let round = egui::Stroke::new(ecad_widgets::tokens::line::SELECTED_PX, ink);
            p.circle_stroke(sign.center(), sign.height() / 3.5, round);
        }
        if let Some(words) = &mark.words {
            let galley = p.layout_no_wrap(words.clone(), font.clone(), ink);
            let at = pos2(sign.right() + NOTE_PAD.x / 2.0, rect.center().y - galley.size().y / 2.0);
            p.galley(at, galley, ink);
        }
    }
}
