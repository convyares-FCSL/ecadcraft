//! The steps of a test as blocks under one another: what is done as a bar, and what is expected of it hanging under that.
//!
//! # Semantics
//! - **A bar** is something that is done, a fault or a wait. The checks that follow it belong to it ([`groups`]); those before the first bar
//!   stand under **At the start**.
//! - **What is picked** gets a frame. Shift picks from one to another, Ctrl one more. A bar is picked with its checks, and takes them along
//!   where it goes; a check goes alone.
//! - **A step is moved** by the dots at its left, or with Alt and an arrow key. A bar lands between two blocks, a check anywhere.
//! - While a test runs nothing can be changed: the mark of the step stands where its dots were, so that nothing jumps.
//! - **Two widths.** In a card the time of a check stands at the right of its row. Wide ([`Look::is_wide`]), the time, the note and what came of the
//!   last run have columns of their own ([`heads`]), and the note is typed there.
//! - It knows no circuit: whoever shows it says what is wrong with a step and what was found, and does what is asked ([`Did`]).

use std::collections::BTreeSet;
use std::ops::Range;

use ecad_simulation::names::PositionNames;
use ecad_simulation::script::{Action, Block, Check, Group, Noted, Outcome, Step, StepResult};
use ecad_text_macros::tr;
use ecad_widgets::control::{TextEntry, link};
use ecad_widgets::pick::{PickList, PickSelect, Picked};
use ecad_widgets::prim::{self, Tone};
use ecad_widgets::tokens::{Icon, fade, line, radius, size, space, ui_type};
use eframe::egui::{self, Align2, Key, Modifiers, Pos2, Rect, Response, Sense, Stroke, StrokeKind, pos2, vec2};

use super::blocks;
use super::script::Wrong;
use super::sentence::{Piece, pieces, with};
use super::words;

/// The height of a step on one line, what each more line takes, and what stands between two blocks.
const ROW_H: f32 = 28.0;
const MORE_H: f32 = 25.0;
const GAP: f32 = space::S;
/// The coloured edge of a block, its dots, its number, and where its words begin: those of a check further in.
const EDGE_W: f32 = 4.0;
const GRIP_W: f32 = 20.0;
const NUMBER_RIGHT: f32 = 46.0;
const WORDS_X: f32 = 52.0;
const CHECK_X: f32 = 68.0;
/// The line that leads from a bar to its check.
const ELBOW_X: f32 = 55.0;
/// What takes a step off, at the right.
const OFF_W: f32 = 24.0;
const ICON: f32 = 10.0;
const MARK: f32 = 12.0;
/// A value in a box: its height, and what is round its words.
const BOX_H: f32 = 20.0;
const BOX_PAD: f32 = 5.0;
/// The field a value is typed in, at least, and the one a device is picked in.
const FIELD_W: f32 = 72.0;
const PICK_W: f32 = 168.0;
/// Between two words.
const WORD_GAP: f32 = 5.0;
/// The dots of a grip.
const DOT_R: f32 = 0.9;
const DOT_GAP: f32 = 4.0;
/// Where the columns of a wide one begin, as parts of its width, and the least room of the last.
const TIME_PART: f32 = 0.38;
const NOTE_PART: f32 = 0.58;
const LAST_W: f32 = 118.0;
/// What the note of a step is called while it is typed.
const NOTE: &str = "note";
/// How near the edge of the list a drag scrolls it, and how fast.
const SCROLL_NEAR: f32 = 24.0;
const SCROLL_BY: f32 = 8.0;

/// A step that waits for the person to say what it is about.
#[derive(Debug, Clone)]
pub(super) struct Slot {
    pub(super) step: usize,
    /// All that can be picked.
    pub(super) list: PickList,
    /// The list was opened.
    pub(super) is_open: bool,
    /// Why what was clicked is not taken.
    pub(super) refused: Option<String>,
}

/// What is shown of a test.
pub(super) struct Look<'a> {
    pub(super) steps: &'a [Noted],
    /// Of each step, what the positions are called that it turns something to.
    pub(super) positions: &'a [PositionNames],
    pub(super) wrong: &'a [Wrong],
    pub(super) outcome: Option<&'a Outcome>,
    /// How many steps are over, in all rounds, and the one at work.
    pub(super) done: usize,
    pub(super) at: Option<usize>,
    /// How long the one at work takes already.
    pub(super) ran_ms: u64,
    pub(super) can_change: bool,
    pub(super) slot: Option<&'a Slot>,
    /// With columns.
    pub(super) is_wide: bool,
    /// The page is beside it: a click there can say what a step is about, and what is off can be asked about there.
    pub(super) has_page: bool,
}

/// Where the columns of a wide list stand.
#[derive(Debug, Clone, Copy)]
struct Columns {
    time: f32,
    note: f32,
    last: f32,
}

impl Columns {
    /// Of a list `width` wide that begins at `left`.
    fn of(left: f32, width: f32) -> Columns {
        let last = left + width - OFF_W - LAST_W;
        Columns { time: left + width * TIME_PART, note: (left + width * NOTE_PART).min(last), last }
    }
}

/// The titles over the columns of a wide list.
pub(super) fn heads(ui: &mut egui::Ui, width: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(width, size::CONTROL_SMALL), Sense::hover());
    let at = Columns::of(rect.left(), width);
    let all = [
        (rect.left() + WORDS_X, tr!("simulation.step.do_and_expect")),
        (at.time, tr!("simulation.steps.time")),
        (at.note, tr!("simulation.script.note")),
        (at.last, tr!("simulation.tests.last")),
    ];
    for (n, (x, words)) in all.into_iter().enumerate() {
        let place = Rect::from_min_max(pos2(x, rect.top()), pos2(all.get(n + 1).map_or(rect.right(), |next| next.0), rect.bottom()));
        let r = ui.interact(place, ui.scope_id().with(("head", n)), Sense::hover());
        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ColumnHeader, true, words));
        let font = ecad_widgets::fonts::font(ui.ctx(), ui_type::SMALL);
        ui.painter().text(place.left_center(), Align2::LEFT_CENTER, words, font, ecad_widgets::color(ecad_widgets::SHELL.text_2));
    }
}

/// What a person did to the steps.
pub(super) enum Did {
    /// These are the steps now, with these picked.
    Set(Vec<Noted>, BTreeSet<usize>),
    Remove(BTreeSet<usize>),
    /// The step at this place is to be given a device.
    Slot(usize),
    /// The step that waits was, by its name.
    Named(String),
    /// Its list was closed, and nothing picked.
    NotNamed,
    /// What else can be expected there is asked for.
    Expects(usize),
    GoTo(usize),
    Why(usize, Pos2),
}

/// What is dragged.
#[derive(Debug)]
struct Drag {
    steps: BTreeSet<usize>,
    /// Where the pointer took it, from its top left.
    held_at: egui::Vec2,
}

/// The list between frames.
#[derive(Debug, Default)]
pub(super) struct List {
    pub(super) picked: BTreeSet<usize>,
    /// Where a pick with Shift begins.
    anchor: Option<usize>,
    /// One that was just put in.
    pub(super) fresh: Option<usize>,
    /// The value being typed: its step, what it is called there and the text so far.
    typing: Option<(usize, &'static str, String)>,
    /// What else can be expected at a step, while that list is open.
    pub(super) expects: Option<(usize, Vec<(Block, Step)>)>,
    drag: Option<Drag>,
    /// The height each block had, by its first step, and the width they had.
    heights: Vec<f32>,
    width: f32,
    /// It was shown beside the page.
    has_page: bool,
    /// Where each step stands in this frame.
    rows: Vec<Rect>,
    /// A step was clicked in this frame: the keys are for the list then.
    is_clicked: bool,
    /// The step that was brought into sight last.
    pub(super) seen: Option<usize>,
    /// The height of the room it was brought into.
    seen_in: f32,
}

/// Whether `step` is a bar, and no check.
pub(super) fn is_bar(step: &Step) -> bool {
    !matches!(step, Step::Check(_))
}

/// The blocks of `steps`: a bar with the checks after it, and first those before any bar.
pub(super) fn groups(steps: &[Noted]) -> Vec<Range<usize>> {
    let mut out: Vec<Range<usize>> = Vec::new();
    for (i, noted) in steps.iter().enumerate() {
        match out.last_mut() {
            Some(last) if !is_bar(&noted.step) => last.end = i + 1,
            Some(_) | None => out.push(i..i + 1),
        }
    }
    out
}

/// `of`, with the checks of every bar among them.
pub(super) fn with_checks(steps: &[Noted], of: &BTreeSet<usize>) -> BTreeSet<usize> {
    let mut out = of.clone();
    for group in groups(steps) {
        if of.contains(&group.start) && steps.get(group.start).is_some_and(|s| is_bar(&s.step)) {
            out.extend(group);
        }
    }
    out
}

/// Where a new step lands: after the last of those that are `picked`, else at the end. A bar goes after the checks that stand there, which would be
/// its own else.
pub(super) fn lands(steps: &[Noted], picked: &BTreeSet<usize>, step: &Step) -> usize {
    let Some(last) = picked.last().copied().filter(|last| *last < steps.len()) else { return steps.len() };
    if !is_bar(step) {
        return last + 1;
    }
    groups(steps).into_iter().find(|group| group.contains(&last)).map_or(steps.len(), |group| group.end)
}

/// `steps` with those at `which` put before the one at `to`, and where they are then.
pub(super) fn moved(steps: &[Noted], which: &BTreeSet<usize>, to: usize) -> (Vec<Noted>, BTreeSet<usize>) {
    let (mut taken, mut rest) = (Vec::new(), Vec::new());
    for (i, step) in steps.iter().enumerate() {
        if which.contains(&i) { taken.push(step.clone()) } else { rest.push(step.clone()) }
    }
    let at = (to - which.range(..to).count()).min(rest.len());
    let now = (at..at + taken.len()).collect();
    rest.splice(at..at, taken);
    (rest, now)
}

/// `200 ms`, `2 s`, `1.5 s`.
pub(super) fn ms_words(ms: f64) -> String {
    if ms < 1000.0 { format!("{} ms", words::number(ms)) } else { format!("{} s", words::number(ms / 1000.0)) }
}

/// The milliseconds of what was typed: with no unit they are that.
fn read_ms(text: &str) -> Option<f64> {
    let text = text.trim();
    let (number, by) = match (text.strip_suffix("ms"), text.strip_suffix('s')) {
        (Some(number), _) => (number, 1.0),
        (None, Some(number)) => (number, 1000.0),
        (None, None) => (text, 1.0),
    };
    let ms = (super::panel::read_number(number)? * by).round();
    (0.0..=f64::from(u32::MAX)).contains(&ms).then_some(ms)
}

/// Whether the number of a step called `called` is a time.
fn is_time(called: &str) -> bool {
    called.ends_with("ms")
}

/// A part of a row.
enum Part {
    Words(String, bool),
    /// What it is about.
    Device(String),
    /// A number, by what it is called in the step.
    Number(&'static str, String),
    /// What is expected.
    Expect(String),
}

impl Part {
    /// The words of a time.
    fn time(&mut self) -> Option<&mut String> {
        match self {
            Part::Number(called, text) if is_time(called) => Some(text),
            Part::Number(..) | Part::Words(..) | Part::Device(_) | Part::Expect(_) => None,
        }
    }
}

/// The parts of a step, and those at its right: the time a check has.
fn parts(step: &Step, positions: &PositionNames) -> (Vec<Part>, Vec<Part>) {
    let Step::Check(check) = step else { return (bar_parts(step, positions), Vec::new()) };
    let Check { what, expect, within_ms, for_ms } = check;
    let block = blocks::label(Block::of(step));
    let mut left = vec![Part::Device(what.name.clone())];
    let state = block.trim_start_matches('=').trim_start();
    if state.len() != block.len() {
        left.push(Part::Words("=".into(), false));
    }
    left.push(Part::Expect(state.to_string()));
    use ecad_simulation::script::Expect;
    if let Expect::Above { of, than } | Expect::Below { of, than } = expect {
        left.push(Part::Number("than", format!("{} {}", words::number(*than), of.unit()).trim_end().to_string()));
    }
    let mut right = Vec::new();
    if let Some(ms) = within_ms {
        right.extend([Part::Words(tr!("simulation.step.within").into(), false), Part::Number("within_ms", ms_words(f64::from(*ms)))]);
    }
    if let Some(ms) = for_ms {
        right.extend([Part::Words(tr!("simulation.step.for").into(), false), Part::Number("for_ms", ms_words(f64::from(*ms)))]);
    }
    (left, right)
}

/// The sentence of what is done, its first word with a capital.
fn bar_parts(step: &Step, positions: &PositionNames) -> Vec<Part> {
    let mut out: Vec<Part> = Vec::new();
    let mut has_unit = false;
    for piece in pieces(step, positions) {
        match piece {
            Piece::Words(mut words) => {
                if std::mem::take(&mut has_unit) {
                    words = words.strip_prefix("ms").map_or(words.clone(), |rest| rest.trim_start().to_string());
                }
                if out.is_empty() {
                    let mut letters = words.chars();
                    words = letters.next().map(|first| first.to_uppercase().chain(letters).collect()).unwrap_or_default();
                }
                if !words.is_empty() {
                    out.push(Part::Words(words, true));
                }
            }
            Piece::Name(name) => out.push(Part::Device(name)),
            Piece::Position(called, name) => out.push(Part::Number(called, name)),
            Piece::Number(called, value) => {
                has_unit = is_time(called);
                out.push(Part::Number(called, if has_unit { ms_words(value) } else { words::number(value) }));
            }
        }
    }
    out
}

/// How a step stands in a run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stand {
    /// Nothing ran.
    None,
    Done,
    AtWork,
    Failed,
    /// The test is not there yet, or never came there.
    Ahead,
}

impl<'a> Look<'a> {
    /// What the positions are called that the step at `i` turns something to.
    fn positions(&self, i: usize) -> &'a PositionNames {
        static NONE: PositionNames = PositionNames::NONE;
        self.positions.get(i).unwrap_or(&NONE)
    }

    /// What came of the step at `i`, in the round the test is in or was last in.
    fn result(&self, i: usize) -> Option<&StepResult> {
        // While it is at its first step of a round, that round has nothing yet.
        let last = if self.at.is_some() { self.done } else { self.done.saturating_sub(1) };
        let round = last.checked_div(self.steps.len())?;
        self.outcome?.steps.get(round * self.steps.len() + i).filter(|s| s.ok.is_some())
    }

    fn stands(&self, i: usize) -> Stand {
        if self.outcome.is_none() {
            return Stand::None;
        }
        match self.result(i).and_then(|r| r.ok) {
            Some(true) => Stand::Done,
            Some(false) => Stand::Failed,
            None if self.at == Some(i) => Stand::AtWork,
            None => Stand::Ahead,
        }
    }

    /// The step to have in sight: the one at work, else the one that failed, else the first with something wrong.
    fn looked_at(&self) -> Option<usize> {
        let failed = || (0..self.steps.len()).find(|i| self.stands(*i) == Stand::Failed);
        self.at.or_else(failed).or_else(|| self.wrong.iter().find_map(|w| w.step))
    }
}

/// Where the parts of a row stand, line by line.
struct Laid {
    left: Vec<(Pos2, f32)>,
    right: Vec<(Pos2, f32)>,
    height: f32,
}

fn text_w(ui: &egui::Ui, text: &str, is_strong: bool) -> f32 {
    crate::shell::bar::text_width(ui, text, if is_strong { ui_type::BODY_EMPHASIS } else { ui_type::BODY })
}

/// What a slot with nothing in it says.
fn device_words(name: &str) -> &str {
    if name.trim().is_empty() { tr!("simulation.settings.pick_device") } else { name }
}

impl List {
    /// Forgets what was picked and typed: another test is shown, or it was changed from elsewhere.
    pub(super) fn forget(&mut self) {
        *self = List::default();
    }

    fn width_of(&self, ui: &egui::Ui, look: &Look<'_>, i: usize, part: &Part) -> f32 {
        let boxed = |text: &str, is_strong: bool| text_w(ui, text, is_strong) + if look.can_change { 2.0 * BOX_PAD } else { 0.0 };
        match part {
            Part::Words(words, is_strong) => text_w(ui, words, *is_strong),
            Part::Device(_) if look.slot.is_some_and(|slot| slot.step == i) => PICK_W,
            Part::Device(name) => boxed(device_words(name), true),
            Part::Number(called, _) if self.typing.as_ref().is_some_and(|(at, name, _)| (*at, *name) == (i, *called)) => FIELD_W,
            Part::Number(_, text) | Part::Expect(text) => boxed(text, false),
        }
    }

    /// Where the parts of the step at `i` stand between `from` and `to`, with the middle of the first line at `middle`. The time of a check is at the
    /// right, on a line of its own where the first has no room for it, or in its `column`.
    fn lay(
        &self, ui: &egui::Ui, look: &Look<'_>, i: usize, (left, right): (&[Part], &[Part]), ([from, end], column): ([f32; 2], Option<[f32; 2]>),
        middle: f32,
    ) -> Laid {
        let to = column.map_or(end, |[begin, _]| begin - space::M);
        let mut at = pos2(from, middle);
        let mut out = Laid { left: Vec::new(), right: Vec::new(), height: ROW_H };
        for part in left {
            let width = self.width_of(ui, look, i, part).min(to - from);
            if at.x > from && at.x + width > to {
                at = pos2(from, at.y + MORE_H);
            }
            out.left.push((at, width));
            at.x += width + WORD_GAP;
        }
        let widths: Vec<f32> = right.iter().map(|part| self.width_of(ui, look, i, part)).collect();
        let whole = widths.iter().sum::<f32>() + WORD_GAP * widths.len().saturating_sub(1) as f32;
        if let Some([from, to]) = column {
            let (first, mut x) = (middle, from);
            let mut y = first;
            for width in widths {
                if x > from && x + width > to {
                    (x, y) = (from, y + MORE_H);
                }
                out.right.push((pos2(x, y), width));
                x += width + WORD_GAP;
            }
            at.y = at.y.max(y);
        } else if !widths.is_empty() {
            if at.x + whole > to {
                at.y += MORE_H;
            }
            let mut x = (to - whole).max(from);
            for width in widths {
                if x > from && x + width > to {
                    (x, at.y) = (from, at.y + MORE_H);
                }
                out.right.push((pos2(x, at.y), width));
                x += width + WORD_GAP;
            }
        }
        out.height = at.y - middle + ROW_H;
        out
    }

    /// Draws the steps. What a person did to them.
    pub(super) fn show(&mut self, ui: &mut egui::Ui, look: &Look<'_>) -> Option<Did> {
        let groups = groups(look.steps);
        self.picked.retain(|i| *i < look.steps.len());
        if (self.width - ui.available_width()).abs() > 1.0 {
            self.width = ui.available_width();
            self.heights.clear();
        }
        self.heights.resize(groups.len(), 0.0);
        self.rows = vec![Rect::NOTHING; look.steps.len()];
        if !look.can_change {
            (self.drag, self.typing, self.expects) = (None, None, None);
        }
        // The card and Manage can both be drawn in the frame that leads from one to the other.
        let id = egui::Id::unique(("ecad.simulation.steps", look.has_page));
        if std::mem::replace(&mut self.has_page, look.has_page) != look.has_page {
            (self.drag, self.typing, self.expects) = (None, None, None);
        }
        let looked_at = look.looked_at();
        // A card that comes or grows under this one takes room from it while a test runs.
        let room = ui.clip_rect().height();
        if look.at.is_some() && (room - self.seen_in).abs() > 1.0 {
            self.seen = None;
        }
        self.seen_in = room;
        let mut did = None;
        ui.spacing_mut().item_spacing.y = 0.0;
        let top = ui.cursor().top();
        for (g, group) in groups.iter().enumerate() {
            let high = self.heights.get(g).copied().filter(|h| *h > 0.0).unwrap_or(ROW_H * (group.len() + 1) as f32);
            let place = Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), high));
            // One that is out of sight only takes its room, so that a long test costs no more than a short one.
            let is_looked_at = looked_at.is_some_and(|i| group.contains(&i)) && self.seen != looked_at;
            if !ui.is_rect_visible(place) && !is_looked_at {
                let each = high / group.len() as f32;
                for (n, i) in group.clone().enumerate() {
                    let row = Rect::from_min_size(place.min + vec2(0.0, each * n as f32), vec2(place.width(), each));
                    self.rows.get_mut(i).map(|r| *r = row).unwrap_or_default();
                }
                ui.advance_cursor_after_rect(place);
                ui.add_space(GAP);
                continue;
            }
            did = self.group(ui, look, group.clone(), id).or(did);
            if let (Some(kept), Some(first), Some(last)) = (self.heights.get_mut(g), self.rows.get(group.start), self.rows.get(group.end - 1)) {
                *kept = last.bottom() - first.top().min(place.top());
            }
            ui.add_space(GAP);
        }
        if let Some(i) = looked_at.filter(|_| self.seen != looked_at) {
            self.seen = looked_at;
            if let Some(row) = self.rows.get(i) {
                // At once: a test can be further than a slow roll would come.
                ui.scroll_to_rect_animation(row.expand(ROW_H), None, egui::style::ScrollAnimation::none());
            }
        }
        if look.can_change {
            let all = Rect::from_min_max(pos2(ui.min_rect().left(), top), pos2(ui.min_rect().right(), ui.cursor().top()));
            did = self.dragged(ui, look, &groups, all).or(did);
            did = self.keys(ui, look, &groups, id).or(did);
        }
        did
    }

    /// One block: its ground, its rows and its edge.
    fn group(&mut self, ui: &mut egui::Ui, look: &Look<'_>, group: Range<usize>, id: egui::Id) -> Option<Did> {
        let s = ecad_widgets::SHELL;
        let c32 = ecad_widgets::color;
        let head = look.steps.get(group.start).map(|noted| Block::of(&noted.step).group()).unwrap_or(Group::Do);
        let is_start = head == Group::Expect;
        let kind = if is_start { Group::Wait } else { head };
        let (top, width) = (ui.cursor().min, ui.available_width());
        let ground = ui.painter().add(egui::Shape::Noop);
        let bar = ui.painter().add(egui::Shape::Noop);
        let mut did = None;
        if is_start {
            let title = Rect::from_min_size(top, vec2(width, ROW_H));
            let font = ecad_widgets::fonts::font(ui.ctx(), ui_type::BODY);
            let words = tr!("simulation.settings.start");
            ui.painter().text(pos2(top.x + WORDS_X, title.center().y), Align2::LEFT_CENTER, words, font, c32(s.text_2));
            let r = ui.interact(title, id.with("start"), Sense::hover());
            r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, words));
            ui.advance_cursor_after_rect(title);
        }
        for i in group.clone() {
            did = self.row(ui, look, i, id).or(did);
        }
        let all = Rect::from_min_max(top, pos2(top.x + width, ui.cursor().top()));
        let round = ecad_widgets::style::corner(radius::CHIP);
        let has_failed = group.clone().any(|i| look.stands(i) == Stand::Failed);
        let edge = if has_failed { s.error } else { s.line_strong };
        let first = self.rows.get(group.start).copied().unwrap_or(all);
        let title = Rect::from_min_max(top, pos2(all.right(), if is_start { first.top() } else { first.bottom() }));
        ui.painter().set(ground, egui::epaint::RectShape::filled(all, round, c32(s.panel)));
        ui.painter().set(bar, egui::epaint::RectShape::filled(title, round, blocks::ground(kind)));
        ui.painter().rect_stroke(all, round, Stroke::new(line::HAIRLINE_PX, c32(edge)), StrokeKind::Inside);
        let colour = match kind {
            _ if has_failed => s.error,
            Group::Wait | Group::Expect => s.text_3,
            Group::Do | Group::Fault => blocks::colour(kind),
        };
        ui.painter().rect_filled(Rect::from_min_size(all.min, vec2(EDGE_W, all.height())), round, c32(colour));
        // Those that are picked and stand together have one frame.
        let mut from: Option<Rect> = None;
        for i in group.start..=group.end {
            let row = self.rows.get(i).copied().filter(|_| i < group.end && look.can_change && self.picked.contains(&i));
            match (from, row) {
                (Some(before), Some(row)) => from = Some(before.union(row)),
                (None, Some(row)) => from = Some(row),
                (Some(frame), None) => {
                    ui.painter().rect_stroke(frame, round, Stroke::new(line::EMPHASIS_PX, c32(s.accent)), StrokeKind::Inside);
                    from = None;
                }
                (None, None) => {}
            }
        }
        did
    }

    fn row(&mut self, ui: &mut egui::Ui, look: &Look<'_>, i: usize, id: egui::Id) -> Option<Did> {
        let noted = look.steps.get(i)?;
        let s = ecad_widgets::SHELL;
        let c32 = ecad_widgets::color;
        let is_check = !is_bar(&noted.step);
        let stand = look.stands(i);
        let positions = look.positions(i);
        let (mut left, mut right) = parts(&noted.step, positions);
        if stand == Stand::AtWork {
            // Of a step with one time, how much of it went by.
            let mut times: Vec<&mut String> = left.iter_mut().chain(&mut right).filter_map(|part| part.time()).collect();
            if let [time] = times.as_mut_slice() {
                **time = tr!("simulation.step.ran", ran = ms_words(look.ran_ms as f64), of = time.clone());
            }
        }
        let (top, width) = (ui.cursor().min, ui.available_width());
        let middle = top.y + ROW_H / 2.0;
        let words_x = top.x + if is_check { CHECK_X } else { WORDS_X };
        let columns = look.is_wide.then(|| Columns::of(top.x, width));
        let bounds = ([words_x, top.x + width - OFF_W], columns.map(|at| [at.time, at.note - space::M]));
        let laid = self.lay(ui, look, i, (&left, &right), bounds, middle);
        let row = Rect::from_min_size(top, vec2(width, laid.height));
        if stand == Stand::AtWork || stand == Stand::Failed {
            let (ink, edge) = if stand == Stand::AtWork { (s.accent, s.accent) } else { (s.error, s.error) };
            let (fill, stroke) = (c32(ink).gamma_multiply(fade::TINT), Stroke::new(line::SELECTED_PX, c32(edge)));
            ui.painter().rect(row, ecad_widgets::style::corner(radius::CHIP), fill, stroke, StrokeKind::Inside);
        }
        // Under its fields, so that these are clicked first.
        let own = ui.interact(row, id.with(("row", i)), if look.can_change { Sense::click() } else { Sense::hover() });
        let says = crate::text::said(&noted.step.sentence_with(positions));
        own.widget_info(|| egui::WidgetInfo::selected(egui::Role::ListItem, true, self.picked.contains(&i), format!("{}. {says}", i + 1)));
        prim::author_id(&own, &format!("ecad.simulation.step.{}", i + 1));
        let mut did = None;
        if own.clicked() {
            self.pick(look, i, ui.input(|x| x.modifiers));
            self.is_clicked = true;
        }
        let is_dim = stand == Stand::Ahead && look.at.is_some() || stand == Stand::Ahead && look.outcome.is_some_and(|o| !o.passed);
        let quiet = if is_dim { s.text_3 } else { s.text_2 };
        let ink = if is_dim { s.text_3 } else { s.text };
        let small = ecad_widgets::fonts::font(ui.ctx(), ui_type::SMALL);
        ui.painter().text(pos2(top.x + NUMBER_RIGHT, middle), Align2::RIGHT_CENTER, (i + 1).to_string(), small, c32(quiet));
        if is_check {
            let (x, stroke) = (top.x + ELBOW_X, Stroke::new(line::HAIRLINE_PX, c32(s.text_3)));
            ui.painter().line_segment([pos2(x, middle - ROW_H / 3.0), pos2(x, middle)], stroke);
            ui.painter().line_segment([pos2(x, middle), pos2(x + space::M, middle)], stroke);
        }
        self.grip(ui, look, i, (row, middle, stand, own.hovered()), id);
        for (part, (at, width)) in left.iter().zip(&laid.left).chain(right.iter().zip(&laid.right)) {
            did = self.part(ui, look, i, (part, *at, *width), if matches!(part, Part::Words(_, false)) { quiet } else { ink }).or(did);
        }
        if let Some(at) = columns {
            let note = Rect::from_min_max(pos2(at.note, middle - BOX_H / 2.0), pos2(at.last - space::M, middle + BOX_H / 2.0));
            did = self.note(ui, look, i, note, (own.hovered(), quiet)).or(did);
            self.last_run(ui, look, i, (pos2(at.last, middle), stand));
        }
        if look.can_change {
            let at = Rect::from_center_size(pos2(row.right() - OFF_W / 2.0, middle), vec2(OFF_W - space::XS, BOX_H));
            if tool(ui, at, Icon::Close, &tr!("simulation.script.remove", n = i + 1)) {
                did = Some(Did::Remove(with_checks(look.steps, &BTreeSet::from([i]))));
            }
            did = self.menu(&own, look, i).or(did);
        } else if self.fresh == Some(i) {
            self.fresh = None;
        }
        ui.advance_cursor_after_rect(row);
        did = below(ui, look, i, [words_x, row.right() - space::M]).or(did);
        let whole = Rect::from_min_max(row.min, pos2(row.right(), ui.cursor().top()));
        if let Some(kept) = self.rows.get_mut(i) {
            *kept = whole;
        }
        did
    }

    /// The note of a step, or the field it is typed in.
    fn note(
        &mut self, ui: &mut egui::Ui, look: &Look<'_>, i: usize, place: Rect, (is_pointed, ink): (bool, ecad_model::palette::Color),
    ) -> Option<Did> {
        let own = look.steps.get(i)?.note.as_deref().unwrap_or_default();
        let c32 = ecad_widgets::color;
        if !look.can_change {
            let galley = ecad_widgets::table::cells::fitted(ui, own, ui_type::BODY, c32(ink), place.width());
            ui.painter().galley(pos2(place.left(), place.center().y - galley.size().y / 2.0), galley, c32(ink));
            return None;
        }
        let name = tr!("simulation.step.note_of", n = i + 1);
        let id = egui::Id::unique(("ecad.simulation.step.note", i));
        if self.typing.as_ref().is_none_or(|(at, called, _)| (*at, *called) != (i, NOTE)) {
            let edge = ecad_widgets::SHELL.line;
            let r = if own.is_empty() {
                empty_note(ui, i, place, is_pointed, &name)
            } else {
                let width = text_w(ui, own, false) + 2.0 * BOX_PAD;
                let at = Rect::from_min_size(place.min, vec2(width.min(place.width()), place.height()));
                let r = boxed(ui, ("note", i), at, own, (false, ink, edge), &name);
                if width > place.width() { r.on_hover_text(own) } else { r }
            };
            if r.clicked() {
                self.typing = Some((i, NOTE, own.to_string()));
                ui.memory_mut(|m| m.request_focus(id));
            }
            return None;
        }
        let (.., typed) = self.typing.as_mut()?;
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(place.expand2(vec2(0.0, (size::CONTROL_SMALL - BOX_H) / 2.0))));
        let field = TextEntry::new(typed, &name).id(id).width(place.width()).show(&mut child);
        if !field.lost_focus() {
            return None;
        }
        let (.., typed) = self.typing.take()?;
        if ui.input(|x| x.key_pressed(Key::Escape)) || typed.trim() == own {
            return None;
        }
        let mut steps = look.steps.to_vec();
        steps.get_mut(i)?.note = Some(typed.trim().to_string()).filter(|note| !note.is_empty());
        Some(Did::Set(steps, self.picked.clone()))
    }

    /// What came of a step in the last run, in its column, with `at` in the middle of its left edge.
    fn last_run(&self, ui: &mut egui::Ui, look: &Look<'_>, i: usize, (at, stand): (Pos2, Stand)) {
        let s = ecad_widgets::SHELL;
        let when = look.result(i).and_then(|r| r.at_ms).map(words::time).unwrap_or_default();
        let (icon, ink, words) = match stand {
            Stand::None | Stand::Ahead => return,
            Stand::Done => (None, s.ok, when),
            Stand::Failed => (Some(Icon::Close), s.error, tr!("simulation.script.not_ok").to_string()),
            Stand::AtWork => (Some(Icon::Play), s.accent_text, tr!("simulation.tests.at_work").to_string()),
        };
        let mark = Rect::from_center_size(at + vec2(MARK / 2.0, 0.0), vec2(MARK, MARK));
        match icon {
            Some(icon) => ecad_widgets::icons::paint(ui.painter(), mark, icon, ecad_widgets::color(ink)),
            None => tick(ui, mark, ecad_widgets::color(ink)),
        }
        let r = ui.interact(Rect::from_min_size(at - vec2(0.0, BOX_H / 2.0), vec2(LAST_W, BOX_H)), ui.scope_id().with(("last", i)), Sense::hover());
        let done = if stand == Stand::Done { tr!("simulation.script.ok") } else { "" };
        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, format!("{done} {words}").trim()));
        let font = ecad_widgets::fonts::font(ui.ctx(), ui_type::BODY);
        ui.painter().text(at + vec2(MARK + space::S, 0.0), Align2::LEFT_CENTER, &words, font, ecad_widgets::color(ink));
    }

    /// The dots a step is moved by, or its mark once the test came there.
    fn grip(&mut self, ui: &mut egui::Ui, look: &Look<'_>, i: usize, (row, middle, stand, is_pointed): (Rect, f32, Stand, bool), id: egui::Id) {
        let s = ecad_widgets::SHELL;
        let c32 = ecad_widgets::color;
        let at = Rect::from_center_size(pos2(row.left() + EDGE_W + GRIP_W / 2.0, middle), vec2(GRIP_W, ROW_H - space::XS));
        let mark = match stand {
            Stand::Done => Some((None, s.ok)),
            Stand::Failed => Some((Some(Icon::Close), s.error)),
            Stand::AtWork => Some((Some(Icon::Play), s.accent_text)),
            Stand::None | Stand::Ahead => None,
        };
        // A wide one has a column for it.
        let mark = mark.filter(|_| !look.is_wide);
        let is_grip = look.can_change && (mark.is_none() || is_pointed);
        if let Some((icon, ink)) = mark.filter(|_| !is_grip) {
            let at = Rect::from_center_size(at.center(), vec2(MARK, MARK));
            match icon {
                Some(icon) => ecad_widgets::icons::paint(ui.painter(), at, icon, c32(ink)),
                None => tick(ui, at, c32(ink)),
            }
        }
        if !look.can_change {
            return;
        }
        let r = ui.interact(at, id.with(("grip", i)), Sense::drag()).on_hover_cursor(egui::CursorIcon::Grab);
        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, tr!("simulation.step.move", n = i + 1)));
        if is_grip {
            let ink = c32(if r.hovered() || r.dragged() { s.text } else { s.text_3 });
            for (x, y) in (-1..=1).flat_map(|x| (-1..=1).map(move |y| (x, y))) {
                ui.painter().circle_filled(at.center() + vec2(x as f32, y as f32) * DOT_GAP, DOT_R, ink);
            }
        }
        if r.drag_started() {
            let own = BTreeSet::from([i]);
            let steps = with_checks(look.steps, if self.picked.contains(&i) { &self.picked } else { &own });
            let held_at = r.interact_pointer_pos().map(|p| p - row.min).unwrap_or_default();
            (self.typing, self.expects) = (None, None);
            self.drag = Some(Drag { steps, held_at });
        }
    }

    fn part(
        &mut self, ui: &mut egui::Ui, look: &Look<'_>, i: usize, (part, at, width): (&Part, Pos2, f32), ink: ecad_model::palette::Color,
    ) -> Option<Did> {
        let s = ecad_widgets::SHELL;
        let place = Rect::from_min_size(at - vec2(0.0, BOX_H / 2.0), vec2(width, BOX_H));
        let plain = |ui: &egui::Ui, text: &str, is_strong: bool| {
            let style = if is_strong { ui_type::BODY_EMPHASIS } else { ui_type::BODY };
            let galley = ecad_widgets::table::cells::fitted(ui, text, style, ecad_widgets::color(ink), width + 1.0);
            ui.painter().galley(at - vec2(0.0, galley.size().y / 2.0), galley, ecad_widgets::color(ink));
        };
        match part {
            Part::Words(text, is_strong) => plain(ui, text, *is_strong),
            Part::Device(name) => {
                if let Some(slot) = look.slot.filter(|slot| slot.step == i) {
                    return picker(ui, slot, name, place, look.has_page);
                }
                if !look.can_change {
                    plain(ui, device_words(name), true);
                    return None;
                }
                let is_wrong = look.wrong.iter().any(|w| w.step == Some(i));
                let is_none = name.trim().is_empty();
                let edge = match (is_none, is_wrong) {
                    (true, _) => s.accent,
                    (false, true) => s.error,
                    (false, false) => s.line,
                };
                let says = tr!("simulation.step.device_of", n = i + 1);
                let ink = if is_none { s.accent_text } else { ink };
                if boxed(ui, ("device", i), place, device_words(name), (true, ink, edge), &says).clicked() {
                    return Some(Did::Slot(i));
                }
            }
            Part::Expect(text) => {
                if !look.can_change {
                    plain(ui, text, true);
                    return None;
                }
                let r = boxed(ui, ("expect", i), place, text, (false, ink, s.line), &tr!("simulation.step.expect_of", n = i + 1));
                if r.clicked() {
                    return Some(Did::Expects(i));
                }
                return self.expected(&r, look, i);
            }
            Part::Number(called, text) => {
                if !look.can_change {
                    plain(ui, text, false);
                    return None;
                }
                return self.number(ui, look, i, (called, text, place), ink);
            }
        }
        None
    }

    /// A number in its box, or in the field it is typed in.
    fn number(
        &mut self, ui: &mut egui::Ui, look: &Look<'_>, i: usize, (called, text, place): (&'static str, &str, Rect), ink: ecad_model::palette::Color,
    ) -> Option<Did> {
        let name = tr!("simulation.script.number", n = i + 1);
        let id = egui::Id::unique(("ecad.simulation.step.number", i, called));
        let is_typed = self.typing.as_ref().is_some_and(|(at, n, _)| (*at, *n) == (i, called));
        if !is_typed {
            if boxed(ui, ("number", i, called), place, text, (false, ink, ecad_widgets::SHELL.line), &name).clicked() {
                self.typing = Some((i, called, text.to_string()));
                ui.memory_mut(|m| m.request_focus(id));
            }
            return None;
        }
        let (.., typed) = self.typing.as_mut()?;
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(place.expand2(vec2(0.0, (size::CONTROL_SMALL - BOX_H) / 2.0))));
        let field = TextEntry::new(typed, &name).id(id).width(place.width()).show(&mut child);
        if !field.lost_focus() {
            return None;
        }
        let (.., typed) = self.typing.take()?;
        if ui.input(|x| x.key_pressed(Key::Escape)) || typed.trim() == text {
            return None;
        }
        let step = &look.steps.get(i)?.step;
        let to = if is_time(called) {
            // An empty time is none.
            if typed.trim().is_empty() {
                return self.set(look, i, without_time(step, called)?);
            }
            read_ms(&typed)
        } else if let Step::Do { action: Action::Turn { .. }, .. } = step {
            look.positions(i).place_of(&typed).map(f64::from)
        } else {
            super::panel::read_number(typed.trim().trim_end_matches(|c: char| !c.is_ascii_digit()))
        };
        let step = with(step, called, to?)?;
        self.set(look, i, step)
    }

    fn set(&self, look: &Look<'_>, i: usize, step: Step) -> Option<Did> {
        let mut steps = look.steps.to_vec();
        steps.get_mut(i)?.step = step;
        Some(Did::Set(steps, self.picked.clone()))
    }

    /// What else can be expected there, in a list under its box.
    fn expected(&mut self, under: &Response, look: &Look<'_>, i: usize) -> Option<Did> {
        let (_, offered) = self.expects.as_ref().filter(|(at, _)| *at == i)?;
        let mut is_open = true;
        let mut picked = None;
        egui::Popup::from_response(under).open_bool(&mut is_open).kind(egui::PopupKind::Menu).show(|ui| {
            ui.set_min_width(FIELD_W * 2.0);
            for (block, step) in offered {
                if prim::ListRow::new(blocks::label(*block)).show(ui).clicked() {
                    picked = Some(step.clone());
                }
            }
            if offered.is_empty() {
                prim::body(ui, tr!("simulation.step.pick_first"), true);
            }
        });
        if crate::shell::keys::escape_pressed(&under.ctx) {
            is_open = false;
        }
        if picked.is_some() || !is_open {
            self.expects = None;
        }
        self.set(look, i, picked?)
    }

    /// The list of a right-click on a step.
    fn menu(&mut self, row: &Response, look: &Look<'_>, i: usize) -> Option<Did> {
        let step = &look.steps.get(i)?.step;
        let mut did = None;
        egui::Popup::context_menu(row).show(|ui| {
            ui.set_min_width(FIELD_W * 2.5);
            if let Step::Check(check) = step {
                for (is_set, called, words) in [
                    (check.within_ms.is_some(), "within_ms", tr!("simulation.step.give_within")),
                    (check.for_ms.is_some(), "for_ms", tr!("simulation.step.give_for")),
                ] {
                    let mut on = is_set;
                    if prim::Checkbox::new(&mut on, words).show(ui).changed() {
                        let to = if on { Some(with_time(check, called)) } else { without_time(step, called) };
                        did = to.and_then(|to| self.set(look, i, to));
                    }
                }
            }
            if prim::ListRow::new(&tr!("simulation.script.remove", n = i + 1)).show(ui).clicked() {
                did = Some(Did::Remove(with_checks(look.steps, &BTreeSet::from([i]))));
            }
        });
        did
    }

    /// Picks the step at `i`, a bar with its checks.
    fn pick(&mut self, look: &Look<'_>, i: usize, keys: Modifiers) {
        let own = with_checks(look.steps, &BTreeSet::from([i]));
        if keys.shift {
            let from = self.anchor.unwrap_or(i);
            self.picked = with_checks(look.steps, &(from.min(i)..=from.max(i)).collect());
            return;
        }
        self.anchor = Some(i);
        self.fresh = None;
        if !keys.command {
            self.picked = own;
        } else if self.picked.contains(&i) {
            self.picked.retain(|p| !own.contains(p));
        } else {
            self.picked.extend(own);
        }
    }

    /// Shows what is dragged and where it lands, and puts it there.
    fn dragged(&mut self, ui: &mut egui::Ui, look: &Look<'_>, groups: &[Range<usize>], all: Rect) -> Option<Did> {
        let drag = self.drag.as_ref()?;
        let (pointer, is_down) = ui.input(|i| (i.pointer.interact_pos(), i.pointer.primary_down()));
        if crate::shell::keys::escape_pressed(ui.ctx()) {
            self.drag = None;
            return None;
        }
        let pointer = pointer?;
        let (to, y) = self.lands_at(look, groups, &drag.steps, pointer.y, all);
        if !is_down {
            let (steps, picked) = moved(look.steps, &drag.steps, to);
            self.drag = None;
            return (steps != look.steps).then_some(Did::Set(steps, picked));
        }
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        let s = ecad_widgets::SHELL;
        let c32 = ecad_widgets::color;
        for row in drag.steps.iter().filter_map(|i| self.rows.get(*i)) {
            ui.painter().rect_filled(*row, 0.0, c32(s.panel).gamma_multiply(fade::HALF));
        }
        ui.painter().line_segment([pos2(all.left(), y), pos2(all.right(), y)], Stroke::new(line::CURRENT_BAR_PX, c32(s.accent)));
        let clip = ui.clip_rect();
        if pointer.y < clip.top() + SCROLL_NEAR {
            ui.scroll_with_delta(vec2(0.0, SCROLL_BY));
        } else if pointer.y > clip.bottom() - SCROLL_NEAR {
            ui.scroll_with_delta(vec2(0.0, -SCROLL_BY));
        }
        // Beside the pointer and under it, so that the line where it lands is in sight.
        let held: Vec<(&Noted, &PositionNames)> = drag.steps.iter().filter_map(|i| Some((look.steps.get(*i)?, look.positions(*i)))).collect();
        let numbers: Vec<usize> = drag.steps.iter().copied().collect();
        let at = pos2(pointer.x - drag.held_at.x + space::L, pointer.y + space::M);
        ghost(ui, &held, &numbers, Rect::from_min_size(at, vec2(all.width(), 0.0)));
        ui.ctx().request_repaint();
        None
    }

    /// Before which step what is dragged lands with the pointer at `y`, and where that is.
    fn lands_at(&self, look: &Look<'_>, groups: &[Range<usize>], steps: &BTreeSet<usize>, y: f32, all: Rect) -> (usize, f32) {
        let has_bar = steps.iter().filter_map(|i| look.steps.get(*i)).any(|noted| is_bar(&noted.step));
        let mut places: Vec<(usize, f32)> = Vec::new();
        for group in groups {
            let Some(first) = self.rows.get(group.start) else { continue };
            // Above the title of those at the start nothing lands.
            places.push((group.start, first.top() - GAP / 2.0));
            if !has_bar {
                places.extend(group.clone().filter_map(|i| Some((i + 1, self.rows.get(i)?.bottom()))));
            }
        }
        places.push((look.steps.len(), self.rows.last().map_or(all.bottom(), |r| r.bottom() + GAP / 2.0)));
        let nearest = places.into_iter().min_by(|a, b| (a.1 - y).abs().total_cmp(&(b.1 - y).abs()));
        nearest.unwrap_or((look.steps.len(), all.bottom()))
    }

    /// The keys, while a step has them: the arrows pick, with Alt they move, Delete takes off.
    fn keys(&mut self, ui: &mut egui::Ui, look: &Look<'_>, groups: &[Range<usize>], id: egui::Id) -> Option<Did> {
        let place = Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), 0.0));
        let r = ui.interact(place, id, Sense::focusable_noninteractive());
        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, tr!("simulation.script.steps")));
        if std::mem::take(&mut self.is_clicked) {
            r.request_focus();
        }
        if !ui.memory(|m| m.has_focus(id)) || self.picked.is_empty() {
            return None;
        }
        ui.memory_mut(|m| {
            m.set_focus_lock_filter(id, egui::EventFilter { vertical_arrows: true, ..egui::EventFilter::default() });
        });
        let pressed = |ui: &mut egui::Ui, keys: Modifiers, key: Key| ui.input_mut(|i| i.consume_key(keys, key));
        let (first, last) = (self.picked.first().copied()?, self.picked.last().copied()?);
        let steps = with_checks(look.steps, &self.picked);
        let has_bar = steps.iter().filter_map(|i| look.steps.get(*i)).any(|noted| is_bar(&noted.step));
        let to = if pressed(ui, Modifiers::ALT, Key::ArrowUp) {
            let before = groups.iter().rev().find(|group| group.start < first).map(|group| group.start);
            if has_bar { before } else { first.checked_sub(1) }
        } else if pressed(ui, Modifiers::ALT, Key::ArrowDown) {
            let after = groups.iter().find(|group| group.start > last).map(|group| group.end);
            if has_bar { after } else { Some(last + 2).filter(|to| *to <= look.steps.len()) }
        } else {
            None
        };
        if let Some(to) = to {
            let (steps, picked) = moved(look.steps, &steps, to);
            self.anchor = picked.first().copied();
            return Some(Did::Set(steps, picked));
        }
        if pressed(ui, Modifiers::NONE, Key::Delete) || pressed(ui, Modifiers::NONE, Key::Backspace) {
            return Some(Did::Remove(steps));
        }
        let next = if pressed(ui, Modifiers::NONE, Key::ArrowUp) {
            first.checked_sub(1)
        } else if pressed(ui, Modifiers::NONE, Key::ArrowDown) {
            Some(last + 1).filter(|i| *i < look.steps.len())
        } else {
            None
        };
        if let Some(i) = next {
            self.pick(look, i, Modifiers::NONE);
            self.rows.get(i).map(|row| ui.scroll_to_rect(*row, None)).unwrap_or_default();
        }
        None
    }
}

/// `check` with a time under `called`, as long as is usual.
fn with_time(check: &Check, called: &str) -> Step {
    const WITHIN_MS: u32 = 200;
    const FOR_MS: u32 = 500;
    let mut out = check.clone();
    if called == "within_ms" {
        out.within_ms = Some(WITHIN_MS);
    } else {
        out.for_ms = Some(FOR_MS);
    }
    Step::Check(out)
}

/// `step` without the time `called`. `None`: it cannot be without it.
fn without_time(step: &Step, called: &str) -> Option<Step> {
    let Step::Check(check) = step else { return None };
    let mut out = check.clone();
    if called == "within_ms" {
        out.within_ms = None;
    } else {
        out.for_ms = None;
    }
    Some(Step::Check(out))
}

/// The field a device is picked in, with its list.
fn picker(ui: &mut egui::Ui, slot: &Slot, name: &str, place: Rect, has_page: bool) -> Option<Did> {
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(place.expand2(vec2(0.0, (size::CONTROL - BOX_H) / 2.0))));
    let says = tr!("simulation.step.device_of", n = slot.step + 1);
    let pick = PickSelect::new(&slot.list, name, device_words(name), &says).author_id("ecad.simulation.step.device").width(place.width());
    let shown = pick.open(!slot.is_open).show(&mut child);
    match shown.picked {
        Some(Picked::Item(name) | Picked::Own(name)) => Some(Did::Named(name)),
        // Beside the page it can still be clicked there.
        None => (!shown.open && !has_page).then_some(Did::NotNamed),
    }
}

/// What is said under a step: what was found where it failed, with where to look, and what is wrong with it.
fn below(ui: &mut egui::Ui, look: &Look<'_>, i: usize, [from, to]: [f32; 2]) -> Option<Did> {
    let failed = look.result(i).filter(|r| r.ok == Some(false));
    let wrong: Vec<&Wrong> = look.wrong.iter().filter(|w| w.step == Some(i) && !w.is_open).collect();
    if failed.is_none() && wrong.is_empty() {
        return None;
    }
    let mut did = None;
    let top = ui.cursor().min;
    let mut child = ui.new_child(egui::UiBuilder::new().id_salt(("below", i)).max_rect(Rect::from_min_max(pos2(from, top.y), pos2(to, f32::MAX))));
    child.spacing_mut().item_spacing.y = space::XXS;
    if let Some(found) = failed {
        let says = words::told(&found.found_said, found.found.as_deref().unwrap_or_default());
        prim::note(&mut child, &says, Tone::Error);
        let name = look.steps.get(i).and_then(|noted| noted.step.what()).map(|what| what.name.clone());
        if let Some(name) = name {
            child.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = space::L;
                if link(ui, &tr!("simulation.step.go_to", name = name)).clicked() {
                    did = Some(Did::GoTo(i));
                }
                if look.has_page {
                    let why = link(ui, tr!("simulation.why_off"));
                    if why.clicked() {
                        did = Some(Did::Why(i, why.rect.left_bottom()));
                    }
                }
            });
        }
    }
    for w in &wrong {
        let short = if w.is_gone { tr!("simulation.step.not_in_drawing") } else { &w.why };
        prim::note(&mut child, short, Tone::Error).on_hover_text(&w.why);
    }
    if look.can_change && wrong.iter().any(|w| w.is_gone) && link(&mut child, tr!("simulation.step.pick_another")).clicked() {
        did = Some(Did::Slot(i));
    }
    let used = Rect::from_min_max(top, pos2(top.x + ui.available_width(), child.min_rect().bottom() + space::XS));
    ui.advance_cursor_after_rect(used);
    did
}

/// What is dragged, beside the pointer.
fn ghost(ui: &egui::Ui, steps: &[(&Noted, &PositionNames)], numbers: &[usize], at: Rect) {
    let s = ecad_widgets::SHELL;
    let c32 = ecad_widgets::color;
    egui::Area::new(egui::Id::unique("ecad.simulation.step.dragged"))
        .order(egui::Order::Tooltip)
        .fixed_pos(at.min)
        .constrain(false)
        .interactable(false)
        .fade_in(false)
        .show(ui.ctx(), |ui| {
            let all = Rect::from_min_size(at.min, vec2(at.width(), ROW_H * steps.len() as f32));
            let round = ecad_widgets::style::corner(radius::CHIP);
            ui.painter().add(ecad_widgets::style::shadow().as_shape(all, round));
            ui.painter().rect(all, round, c32(s.panel), Stroke::new(line::EMPHASIS_PX, c32(s.accent)), StrokeKind::Inside);
            for (n, ((noted, positions), number)) in steps.iter().zip(numbers).enumerate() {
                let row = Rect::from_min_size(all.min + vec2(0.0, ROW_H * n as f32), vec2(all.width(), ROW_H));
                let group = Block::of(&noted.step).group();
                if group != Group::Expect {
                    ui.painter().rect_filled(row.shrink(line::EMPHASIS_PX), round, blocks::ground(group));
                }
                let font = |style| ecad_widgets::fonts::font(ui.ctx(), style);
                let y = row.center().y;
                ui.painter().text(
                    pos2(row.left() + NUMBER_RIGHT, y),
                    Align2::RIGHT_CENTER,
                    (number + 1).to_string(),
                    font(ui_type::SMALL),
                    c32(s.text_2),
                );
                let x = row.left() + if group == Group::Expect { CHECK_X } else { WORDS_X };
                let (left, right) = parts(&noted.step, positions);
                let of = |part: &Part| match part {
                    Part::Words(text, _) | Part::Number(_, text) | Part::Expect(text) => text.clone(),
                    Part::Device(name) => device_words(name).to_string(),
                };
                let words = left.iter().chain(&right).map(of).collect::<Vec<_>>().join(" ");
                let galley = ecad_widgets::table::cells::fitted(ui, &words, ui_type::BODY, c32(s.text), row.right() - x - space::S);
                ui.painter().galley(pos2(x, y - galley.size().y / 2.0), galley, c32(s.text));
            }
        });
}

/// A value in a box that is clicked to change it.
fn boxed(
    ui: &mut egui::Ui, id: impl std::hash::Hash + std::fmt::Debug, at: Rect, text: &str,
    (is_strong, ink, edge): (bool, ecad_model::palette::Color, ecad_model::palette::Color), name: &str,
) -> Response {
    let s = ecad_widgets::SHELL;
    let c32 = ecad_widgets::color;
    let r = ui.interact(at, ui.scope_id().with(("box", id)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("{name}: {text}")));
    let edge = if r.hovered() || r.has_focus() { s.accent } else { edge };
    let round = ecad_widgets::style::corner(radius::CHIP);
    ui.painter().rect(at, round, c32(s.raised), Stroke::new(line::HAIRLINE_PX, c32(edge)), StrokeKind::Inside);
    let style = if is_strong { ui_type::BODY_EMPHASIS } else { ui_type::BODY };
    let galley = ecad_widgets::table::cells::fitted(ui, text, style, c32(ink), at.width() - 2.0 * BOX_PAD + 1.0);
    ui.painter().galley(pos2(at.left() + BOX_PAD, at.center().y - galley.size().y / 2.0), galley, c32(ink));
    r
}

/// Where a step has no note yet: the way to give it one, seen while its row `is_pointed` at.
fn empty_note(ui: &mut egui::Ui, i: usize, at: Rect, is_pointed: bool, name: &str) -> Response {
    let s = ecad_widgets::SHELL;
    let c32 = ecad_widgets::color;
    let r = ui.interact(at, ui.scope_id().with(("empty_note", i)), Sense::click()).on_hover_cursor(egui::CursorIcon::Text);
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
    if is_pointed || r.hovered() || r.has_focus() {
        let edge = Stroke::new(line::HAIRLINE_PX, c32(if r.hovered() || r.has_focus() { s.accent } else { s.line }));
        ui.painter().rect(at, ecad_widgets::style::corner(radius::CHIP), c32(s.raised), edge, StrokeKind::Inside);
        let font = ecad_widgets::fonts::font(ui.ctx(), ui_type::BODY);
        ui.painter().text(at.left_center() + vec2(BOX_PAD, 0.0), Align2::LEFT_CENTER, tr!("simulation.step.add_note"), font, c32(s.text_3));
    }
    r
}

/// The mark of what is done.
fn tick(ui: &egui::Ui, at: Rect, ink: egui::Color32) {
    let points = [(0.1, 0.55), (0.4, 0.85), (0.95, 0.15)].map(|(x, y)| at.min + at.size() * vec2(x, y));
    ui.painter().line(points.to_vec(), Stroke::new(line::EMPHASIS_PX, ink));
}

/// A small button with an icon.
fn tool(ui: &mut egui::Ui, at: Rect, icon: Icon, name: &str) -> bool {
    let s = ecad_widgets::SHELL;
    let r = ui.interact(at, ui.scope_id().with(("tool", name)), Sense::click());
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
    if r.hovered() {
        ui.painter().rect_filled(at, ecad_widgets::style::corner(radius::CHIP), ecad_widgets::color(s.hover));
    }
    let ink = if r.hovered() { s.text } else { s.text_3 };
    ecad_widgets::icons::paint(ui.painter(), Rect::from_center_size(at.center(), vec2(ICON, ICON)), icon, ecad_widgets::color(ink));
    r.on_hover_text(name).clicked()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A bar as `B`, a check as `c`, each with its number.
    fn steps(of: &str) -> Vec<Noted> {
        let step = |(i, c): (usize, char)| {
            let mut step = if c == 'B' { Block::Press.step() } else { Block::IsOn.step() };
            step.what_mut().unwrap().name = format!("{c}{i}");
            Noted::from(step)
        };
        of.chars().enumerate().map(step).collect()
    }

    fn names(steps: &[Noted]) -> String {
        steps.iter().filter_map(|noted| noted.step.what()).map(|what| what.name.as_str()).collect::<Vec<_>>().join(" ")
    }

    #[test]
    fn a_bar_has_the_checks_after_it_and_takes_them_along() {
        let all = steps("ccBcBBc");
        assert_eq!(groups(&all), [0..2, 2..4, 4..5, 5..7]);
        assert_eq!(with_checks(&all, &BTreeSet::from([2])), BTreeSet::from([2, 3]));
        assert_eq!(with_checks(&all, &BTreeSet::from([3])), BTreeSet::from([3]), "a check goes alone");
        let (now, at) = moved(&all, &BTreeSet::from([2, 3]), 5);
        assert_eq!((names(&now).as_str(), at), ("c0 c1 B4 B2 c3 B5 c6", BTreeSet::from([3, 4])));
        let (now, at) = moved(&all, &BTreeSet::from([5, 6]), 0);
        assert_eq!((names(&now).as_str(), at), ("B5 c6 c0 c1 B2 c3 B4", BTreeSet::from([0, 1])));
        let (now, _) = moved(&all, &BTreeSet::from([0, 3]), 7);
        assert_eq!(names(&now), "c1 B2 B4 B5 c6 c0 c3");
    }

    #[test]
    fn a_new_step_lands_after_what_is_picked_and_takes_no_check_from_another() {
        let all = steps("cBccB");
        let (bar, check) = (Block::Press.step(), Block::IsOff.step());
        for (picked, after_bar, after_check) in [(vec![], 5, 5), (vec![1], 4, 2), (vec![2], 4, 3), (vec![0], 1, 1), (vec![4], 5, 5)] {
            let picked = BTreeSet::from_iter(picked);
            assert_eq!((lands(&all, &picked, &bar), lands(&all, &picked, &check)), (after_bar, after_check), "{picked:?}");
        }
    }

    #[test]
    fn a_time_reads_with_and_without_its_unit() {
        for (text, ms) in [("200", 200.0), ("200 ms", 200.0), ("2 s", 2000.0), ("1.5s", 1500.0), ("0", 0.0)] {
            assert_eq!(read_ms(text), Some(ms), "{text}");
        }
        assert!(["", "soon", "-5", "99999999999"].iter().all(|text| read_ms(text).is_none()));
        assert_eq!((ms_words(200.0), ms_words(2000.0), ms_words(1500.0)), ("200 ms".into(), "2 s".into(), "1.5 s".to_string()));
    }
}
