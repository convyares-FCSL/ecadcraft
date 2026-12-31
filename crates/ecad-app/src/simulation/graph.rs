//! The graph at the foot of the page: rows one under the other on one scale of time, what each was, and two cursors.
//!
//! # Semantics
//! - It is hidden until it is asked for, by its button or by putting something on it. What is on it is kept for the project as the lists
//!   are ([`super::lists::View`]); what the rows did is the trial's ([`ecad_engine::simulation::graph`]).
//! - The time runs along at the right edge. A drag moves it back, where it stands until **Now** or a double-click goes to now again. How
//!   much time is shown is picked in the head, or made with the wheel ([`super::graph_time`]).
//! - A click sets the first cursor, the next the second, a third begins again. Near a change of the row clicked, else of any row, the
//!   cursor stands on the change.
//! - The rows are asked for the time shown only, and not again before they would look other ([`Traces`]).
//! - After **Stop** the lines stay as they were until the next Run, to be read, measured and saved.

use std::sync::Arc;

use ecad_engine::simulation::Trial;
use ecad_engine::simulation::graph::{GraphRow, Graphed, Recorded, SHOT_LINE, Shot, ShotRow, Traced, Traces, height, marks};
use ecad_engine::simulation::tests::{write_bytes, write_file};
use ecad_model::palette::Color;
use ecad_simulation::model::Thing;
use ecad_simulation::record::{Row, Shown};
use ecad_text_macros::tr;
use ecad_widgets::prim::{self, Button, IconButton, Tone};
use ecad_widgets::tokens::{Icon, hue, line, radius, size, space, ui_type};
use ecad_widgets::{paging, splitter};
use eframe::egui::{self, Rect, Sense, Shape, Stroke, StrokeKind, pos2, vec2};

use super::graph_time::{self, Chosen, Time, TimeShown};
use super::words;
use crate::shell::app::App;
use crate::shell::pick::PickFor;

/// The panel's stable id.
pub(crate) const GRAPH: &str = "ecad.simulation.graph";
/// How high it is at first and at least, and how much of the page it covers at most.
const HIGH: f32 = 290.0;
const LEAST_HIGH: f32 = 130.0;
const MOST_PART: f32 = 0.75;
const ROW_H: f32 = 40.0;
/// The columns beside the lines: the name, which in a narrow panel is a part of it, a value, and the cross.
const NAME_W: f32 = 190.0;
const NAME_PART: f32 = 0.24;
const VALUE_W: f32 = 84.0;
const CROSS_W: f32 = 28.0;
/// The room over and under a line in its row.
const INSIDE: f32 = 7.0;
/// The scale of time under the rows.
const SCALE_H: f32 = 20.0;
/// Between two times of the scale, at least.
const APART: f32 = space::S;
/// So wide the head has room for one line.
const ONE_LINE_W: f32 = 860.0;
/// How much of the time shown stays with one notch of the wheel, which is so many points.
const NOTCH: f64 = 0.8;
const NOTCH_PX: f32 = 40.0;
/// So near a change, in points, a cursor stands on it.
const NEAR: f32 = 7.0;

/// What of the graph goes into a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GraphFile {
    /// Every change of every row, as a table.
    Csv,
    /// What is shown.
    Picture,
}

impl GraphFile {
    /// The kind of file by its name, and its ending.
    pub(crate) fn kind(self) -> (&'static str, &'static str) {
        match self {
            GraphFile::Csv => ("CSV", "csv"),
            GraphFile::Picture => ("PNG", "png"),
        }
    }
}

/// How the graph is shown.
#[derive(Debug)]
pub(crate) struct Graph {
    pub(super) is_on: bool,
    high: f32,
    pub(super) time: Time,
    /// The lines as they were drawn last.
    traces: Traces,
    cursors: [Option<u64>; 2],
    /// The cursors before the last click, which a double-click brings back.
    before: [Option<u64>; 2],
    /// The row whose name is dragged.
    dragged: Option<usize>,
    /// Why a file was not written, or what was typed is no time.
    failed: Option<String>,
    /// The trial and the rows the record has.
    follows: Option<(u64, Vec<GraphRow>)>,
    /// What the rows did in the trial that was stopped last.
    pub(super) over: Option<Recorded>,
}

impl Default for Graph {
    fn default() -> Graph {
        Graph {
            is_on: false,
            high: HIGH,
            time: Time::default(),
            traces: Traces::default(),
            cursors: [None; 2],
            before: [None; 2],
            dragged: None,
            failed: None,
            follows: None,
            over: None,
        }
    }
}

/// A row as it is shown.
struct Line {
    /// Its place among the rows that are kept.
    place: usize,
    thing: Thing,
    row: Shown,
    name: String,
    what: String,
    now: String,
    at: [String; 2],
    traced: Arc<Traced>,
}

/// What a person did there.
enum Did {
    Close,
    Now,
    Time(Chosen),
    Save(GraphFile),
    Remove(usize),
    Move(usize, usize),
    GoTo(Thing),
    /// So high from now on.
    High(f32),
}

/// What the mouse did on the lines.
#[derive(Default)]
struct Mouse {
    /// A click at this time, on this row.
    clicked: Option<(f64, usize)>,
    is_double: bool,
    /// Milliseconds the time was dragged by.
    dragged_ms: f64,
}

/// The time across the panel.
#[derive(Clone, Copy)]
struct Across {
    left: f32,
    right: f32,
    from: f64,
    to: f64,
}

impl Across {
    fn x(&self, ms: f64) -> f32 {
        self.left + ((ms - self.from) / (self.to - self.from)) as f32 * (self.right - self.left)
    }

    fn ms(&self, x: f32) -> f64 {
        self.from + f64::from((x - self.left) / (self.right - self.left).max(1.0)) * (self.to - self.from)
    }

    fn ms_of(&self, points: f32) -> f64 {
        f64::from(points / (self.right - self.left).max(1.0)) * (self.to - self.from)
    }

    fn whole(&self) -> [u64; 2] {
        [self.from.max(0.0) as u64, self.to.ceil().max(0.0) as u64]
    }

    /// How wide [`Across::whole`] is.
    fn whole_width(&self) -> f64 {
        let [from, to] = self.whole();
        f64::from(self.x(to as f64) - self.x(from as f64))
    }
}

/// The colours of the two cursors.
fn cursor_inks() -> [Color; 2] {
    [hue::ORANGE, hue::PURPLE].map(|hue| if ecad_widgets::SHELL.dark { hue.dark } else { hue.light })
}

/// The rows as they are, with the lines `traced` of each.
fn lines(t: &dyn Graphed, rows: &[GraphRow], traced: &[Option<Arc<Traced>>], cursors: [Option<u64>; 2]) -> Vec<Line> {
    let now = t.record().now_ms();
    let line = |(place, (kept, traced)): (usize, (&GraphRow, &Option<Arc<Traced>>))| {
        let (row, traced) = (t.row_of(kept)?, traced.clone()?);
        let ends = traced.range.filter(|_| row.shown != Shown::OnOff).map(|[lo, hi]| {
            let of = |x: f64| words::number((x * 100.0).round() / 100.0);
            let ends = if lo == hi { of(lo) } else { format!("{}\u{2026}{}", of(lo), of(hi)) };
            format!(", {ends} {}", row.unit)
        });
        Some(Line {
            place,
            thing: row.thing,
            row: row.shown,
            name: row.name.clone(),
            what: format!("{}{}", words::shown(row.shown), ends.unwrap_or_default().trim_end()),
            now: words::change(row.at(now), row),
            at: cursors.map(|c| words::change(c.and_then(|ms| row.at(ms)), row)),
            traced,
        })
    };
    rows.iter().zip(traced).enumerate().filter_map(line).collect()
}

/// The change of `row` that is nearest to `ms`, with how far it is.
fn nearest(row: &Row, ms: u64) -> Option<(u64, u64)> {
    let of = [row.last_edge(ms.saturating_add(1)), row.next_edge(ms)];
    of.into_iter().flatten().map(|c| (c.at_ms.abs_diff(ms), c.at_ms)).min()
}

impl App {
    /// Reads what the rows did: of the trial, or of the one that was stopped last. `None`: there is neither.
    fn graphed<R>(&mut self, f: impl FnOnce(&dyn Graphed) -> R) -> Option<R> {
        if self.simulation.is_on {
            return self.trial(|_, t| f(t));
        }
        self.simulation.graph.over.as_ref().map(|over| f(over))
    }

    /// The part of `clear` that the graph leaves.
    pub(crate) fn clear_of_graph(&self, clear: Rect) -> Rect {
        let graph = &self.simulation.graph;
        if !(self.simulation_shown() && graph.is_on) {
            return clear;
        }
        Rect::from_min_max(clear.min, pos2(clear.right(), clear.bottom() - graph.high_in(clear)))
    }

    /// Has the trial record the rows that are kept, where they or the trial are others.
    pub(super) fn follow_graph(&mut self, serial: u64, rows: &[GraphRow]) {
        let graph = &mut self.simulation.graph;
        if graph.follows.as_ref().is_some_and(|(of, kept)| *of == serial && kept == rows) {
            return;
        }
        if graph.follows.as_ref().is_none_or(|(of, _)| *of != serial) {
            graph.time.go_to_now();
            (graph.cursors, graph.before) = ([None; 2], [None; 2]);
        }
        graph.follows = Some((serial, rows.to_vec()));
        self.trial_mut(|p| p.trial_mut().map(|t| t.follow_rows(rows)));
    }

    /// Puts what each thing shows on the graph, and shows it, or takes it off.
    pub(super) fn put_on_graph(&mut self, what: &[(Thing, Shown)], is_on: bool) {
        let row = |t: &Trial, (thing, shown): &(Thing, Shown)| Some(GraphRow::new(t.kept(*thing)?, *shown));
        let rows = self.circuit(|_, t| what.iter().filter_map(|w| row(t, w)).collect::<Vec<GraphRow>>()).unwrap_or_default();
        self.keep_simulation_view(|v| {
            v.graph.retain(|r| is_on || !rows.contains(r));
            for row in rows.into_iter().filter(|_| is_on) {
                if !v.graph.contains(&row) {
                    v.graph.push(row);
                }
            }
        });
        self.simulation.graph.is_on |= is_on;
        self.read_simulation();
    }

    /// Writes the graph as the file at `path`.
    pub fn save_graph(&mut self, file: GraphFile, path: &str) {
        let done = match file {
            GraphFile::Csv => {
                // As every CSV of the program: no cell is read as a formula.
                let rows = self.simulation_view().graph;
                let text = self.graphed(|t| t.csv(&rows, true));
                text.map(|text| write_file(path, &text))
            }
            GraphFile::Picture => self.graph_shot().map(|shot| shot.png().and_then(|png| write_bytes(path, &png))),
        };
        self.simulation.graph.failed = done.and_then(Result::err).map(|e| e.to_string());
    }

    /// The graph as it is shown, for a picture.
    fn graph_shot(&mut self) -> Option<Shot> {
        let rows = self.simulation_view().graph;
        let (cursors, time) = (self.simulation.graph.cursors, self.graph_time(SHOT_LINE)?);
        let time = [time[0].max(0.0) as u64, time[1].ceil() as u64];
        let made = self.graphed(|t| lines(t, &rows, Traces::default().of(t, 0, &rows, time, SHOT_LINE), cursors))?;
        let row = |l: Line| {
            let [first, second] = l.at;
            ShotRow { name: l.name, what: l.what, values: [l.now, first, second], range: l.traced.range, lines: l.traced.lines.clone() }
        };
        Some(Shot { from_ms: time[0], to_ms: time[1], cursors, title: self.between_cursors(), rows: made.into_iter().map(row).collect() })
    }

    /// The time of the trial.
    fn graph_now(&mut self) -> Option<f64> {
        self.graphed(|t| t.record().now_ms()).map(|ms| ms as f64)
    }

    /// The time shown, from and to, on lines `width` wide.
    fn graph_time(&mut self, width: f64) -> Option<[f64; 2]> {
        let now = self.graph_now()?;
        Some(self.simulation.graph.time.ends(now, width))
    }

    /// Shows this much time, now and the next time the project is open.
    fn show_graph_time(&mut self, time: TimeShown) {
        self.simulation.graph.time.show(time);
        self.simulation.graph.failed = None;
        self.keep_graph_time();
    }

    fn keep_graph_time(&mut self) {
        let shown = self.simulation.graph.time.shown;
        self.keep_simulation_view(|v| v.graph_time = Some(shown).filter(|time| *time != TimeShown::default()));
    }

    /// What the cursors say.
    fn between_cursors(&self) -> String {
        match self.simulation.graph.cursors {
            [Some(a), Some(b)] => tr!("simulation.graph.between", time = words::time(a.abs_diff(b))),
            [Some(a), None] => tr!("simulation.graph.one_cursor", time = words::time(a)),
            [None, _] => tr!("simulation.graph.no_cursor").to_string(),
        }
    }

    /// Draws the panel over the foot of the page.
    pub(super) fn simulation_graph(&mut self, ui: &egui::Ui) {
        let (Some(page), Some(slots), true) = (self.shell.page_rect, self.shell.slots, self.simulation.graph.is_on) else { return };
        let clear = slots.clear_of_ribbon(page);
        let high = self.simulation.graph.high_in(clear);
        let rect = Rect::from_min_max(pos2(clear.left() + space::M, clear.bottom() - high), pos2(clear.right() - space::M, clear.bottom()));
        if rect.width() < NAME_W + 3.0 * VALUE_W {
            return;
        }
        let mut did = None;
        egui::Area::new(egui::Id::unique(GRAPH)).order(egui::Order::Middle).fixed_pos(rect.min).constrain(false).show(ui.ctx(), |ui| {
            let s = ecad_widgets::SHELL;
            let edge = Stroke::new(line::HAIRLINE_PX, ecad_widgets::color(s.line));
            let corner = ecad_widgets::style::corner(radius::CARD);
            ui.painter().add(ecad_widgets::style::shadow().as_shape(rect, corner));
            ui.painter().rect(rect, corner, ecad_widgets::color(s.panel), edge, StrokeKind::Inside);
            ui.allocate_rect(rect, Sense::hover());
            let inside = rect.shrink2(vec2(space::L, space::XS));
            let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(inside).layout(egui::Layout::top_down(egui::Align::Min)));
            ui.set_clip_rect(rect);
            ui.spacing_mut().item_spacing = vec2(space::S, 0.0);
            let grip = splitter::horizontal(&mut ui, tr!("simulation.graph.higher"));
            if grip.dragged() {
                did = Some(Did::High((high - grip.drag_delta().y).max(LEAST_HIGH)));
            }
            did = self.graph_head(&mut ui).or(did.take());
            did = self.graph_rows(&mut ui).or(did.take());
        });
        self.do_to_graph(did);
    }

    fn do_to_graph(&mut self, did: Option<Did>) {
        let graph = &mut self.simulation.graph;
        match did {
            Some(Did::Close) => graph.is_on = false,
            Some(Did::Now) => graph.time.go_to_now(),
            Some(Did::Time(Chosen::Time(time))) => self.show_graph_time(time),
            Some(Did::Time(Chosen::NoTime(typed))) => graph.failed = Some(tr!("simulation.graph.no_time", typed = typed)),
            Some(Did::High(high)) => graph.high = high,
            Some(Did::Save(file)) => self.choose_file(PickFor::SaveGraph(file)),
            Some(Did::GoTo(thing)) => self.go_to_thing(thing),
            Some(Did::Remove(place)) => {
                self.keep_simulation_view(|v| {
                    if place < v.graph.len() {
                        v.graph.remove(place);
                    }
                });
                self.read_simulation();
            }
            Some(Did::Move(from, to)) => {
                self.keep_simulation_view(|v| {
                    if from < v.graph.len() && to < v.graph.len() {
                        let row = v.graph.remove(from);
                        v.graph.insert(to, row);
                    }
                });
                self.read_simulation();
            }
            None => {}
        }
    }

    /// The line over the rows: the time shown, what the cursors say, and the buttons. Where it has no room it is two lines.
    fn graph_head(&mut self, ui: &mut egui::Ui) -> Option<Did> {
        let now = self.graph_now();
        let is_on = self.simulation.is_on;
        let has_rows = is_on && self.simulation.graph.follows.as_ref().is_some_and(|(_, rows)| !rows.is_empty()) || self.has_stopped_lines();
        let is_wide = ui.available_width() >= ONE_LINE_W;
        let (mut did, mut done) = (None, None);
        ui.horizontal(|ui| {
            ui.set_min_height(size::CONTROL);
            prim::heading(ui, tr!("simulation.graph.title"));
            if !is_on && has_rows {
                prim::badge(ui, tr!("simulation.graph.stopped"), Tone::Warning).on_hover_text(tr!("simulation.graph.stopped_how"));
            }
            did = self.graph_time_head(ui, now, is_wide);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.add(IconButton::new(Icon::Close, tr!("simulation.graph.hide"))).clicked() {
                    done = Some(Did::Close);
                }
                if is_wide {
                    done = self.graph_foot_of_head(ui, has_rows).or(done.take());
                }
            });
        });
        if !is_wide {
            ui.horizontal(|ui| {
                ui.set_min_height(size::CONTROL);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| done = self.graph_foot_of_head(ui, has_rows).or(done.take()));
            });
        }
        done.or(did)
    }

    /// How much time is shown, and how far it was moved back, with the way to now.
    fn graph_time_head(&self, ui: &mut egui::Ui, now: Option<f64>, is_wide: bool) -> Option<Did> {
        let time = &self.simulation.graph.time;
        if is_wide {
            ui.add_space(space::M);
            prim::body(ui, tr!("simulation.graph.time_shown"), true);
        }
        let mut did = graph_time::list(ui, time.shown).map(Did::Time);
        if let Some(ms) = now.and_then(|now| time.behind(now)) {
            let far = tr!("simulation.graph.back", time = graph_time::lasting(ms));
            prim::badge(ui, far, Tone::Warning).on_hover_text(tr!("simulation.graph.back_how"));
            if ui.add(Button::new(tr!("shell.compare.now")).small()).clicked() {
                did = Some(Did::Now);
            }
        }
        did
    }

    /// The buttons that save it, from the right, and in the room they leave what the cursors say, or what went wrong.
    fn graph_foot_of_head(&self, ui: &mut egui::Ui, has_rows: bool) -> Option<Did> {
        let mut did = None;
        let no_dialog = self.typed_paths().then(|| tr!("simulation.script.no_dialog"));
        let nothing = (!has_rows).then(|| tr!("simulation.graph.nothing_to_save"));
        for (words, file) in [(tr!("simulation.graph.save_picture"), GraphFile::Picture), (tr!("simulation.graph.save_csv"), GraphFile::Csv)] {
            let button = Button::new(words).small();
            if ui.add(if let Some(why) = nothing.or(no_dialog) { button.disabled(why) } else { button }).clicked() {
                did = Some(Did::Save(file));
            }
        }
        ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
            if let Some(why) = &self.simulation.graph.failed {
                prim::note(ui, why, Tone::Error);
            } else if has_rows {
                prim::body(ui, &self.between_cursors(), self.simulation.graph.cursors[1].is_none());
            }
        });
        did
    }

    fn graph_rows(&mut self, ui: &mut egui::Ui) -> Option<Did> {
        let rows = self.simulation_view().graph;
        let all = ui.available_rect_before_wrap();
        let cursors = self.simulation.graph.cursors;
        let values = 1 + cursors.iter().flatten().count();
        let (left, right) = (all.left() + NAME_W.min(all.width() * NAME_PART), all.right() - CROSS_W - VALUE_W * values as f32);
        let Some([from, to]) = self.graph_time(f64::from(right - left)) else {
            prim::body(ui, if rows.is_empty() { tr!("simulation.graph.empty") } else { tr!("simulation.graph.at_rest") }, true);
            return None;
        };
        if rows.is_empty() {
            prim::body(ui, tr!("simulation.graph.empty"), true);
            return None;
        }
        let across = Across { left, right, from, to };
        let (time, width) = (across.whole(), across.whole_width());
        // One that was stopped has no more to say than when it ran, and its rows are looked up another way.
        let trial = self.simulation.serial * 2 + u64::from(self.simulation.is_on);
        let mut traces = std::mem::take(&mut self.simulation.graph.traces);
        let made = self.graphed(|t| lines(t, &rows, traces.of(t, trial, &rows, time, width), cursors)).unwrap_or_default();
        self.simulation.graph.traces = traces;
        self.wheel_on_graph(ui, Rect::from_x_y_ranges(across.left..=across.right, all.y_range()), &across);
        let mut dragged = self.simulation.graph.dragged;
        let (mut did, mut mouse) = (None, Mouse::default());
        let room = Rect::from_min_max(all.min, pos2(all.right(), all.bottom() - SCALE_H));
        let mut list = ui.new_child(egui::UiBuilder::new().max_rect(room).layout(egui::Layout::top_down(egui::Align::Min)));
        list.spacing_mut().item_spacing = vec2(0.0, 0.0);
        list.set_clip_rect(room.intersect(ui.clip_rect()));
        let mut drawn: Vec<(usize, Rect)> = Vec::new();
        paging::list(&mut list, egui::Id::unique(GRAPH).with("rows"), made.len(), ROW_H, None, |ui, i| {
            let Some(l) = made.get(i) else { return };
            let rect = Rect::from_min_size(ui.cursor().min, vec2(all.width(), ROW_H));
            drawn.push((l.place, rect));
            did = one_row(ui, l, rect, &across, cursors, &mut dragged, &mut mouse).or(did.take());
        });
        // Let go over another row, a name takes its place.
        if let Some(place) = dragged
            && let Some(at) = ui.input(|i| i.pointer.interact_pos())
        {
            let onto = drawn.iter().find(|(_, r)| r.y_range().contains(at.y)).copied();
            if let Some((to, r)) = onto {
                let y = if to > place { r.bottom() } else { r.top() };
                ui.painter().hline(r.x_range(), y, Stroke::new(line::EMPHASIS_PX, ecad_widgets::color(ecad_widgets::SHELL.accent)));
            }
            if !ui.input(|i| i.pointer.primary_down()) {
                dragged = None;
                did = onto.filter(|(to, _)| *to != place).map(|(to, _)| Did::Move(place, to)).or(did);
            }
        }
        self.simulation.graph.dragged = dragged;
        let foot = drawn.iter().map(|(_, r)| r.bottom()).fold(room.top(), f32::max);
        scale(ui, &across, [room.top(), foot], all.bottom());
        self.mouse_on_graph(&mouse, &across, &made);
        did
    }

    /// The wheel over the lines: the time shown is shorter or longer, at now or round the pointer.
    fn wheel_on_graph(&mut self, ui: &egui::Ui, plot: Rect, across: &Across) {
        let Some(at) = ui.input(|i| i.pointer.hover_pos()).filter(|at| plot.contains(*at) && ui.clip_rect().contains(*at)) else { return };
        let turned = ui.input_mut(|i| std::mem::take(&mut i.smooth_scroll_delta).y);
        if turned == 0.0 {
            return;
        }
        let now = self.graph_now().unwrap_or(across.to);
        let times = NOTCH.powf(f64::from(turned / NOTCH_PX));
        if self.simulation.graph.time.turn(times, across.ms(at.x), [across.from, across.to], now, self.simulation.now.is_running) {
            self.simulation.graph.failed = None;
            self.keep_graph_time();
        }
        ui.ctx().request_repaint();
    }

    fn mouse_on_graph(&mut self, mouse: &Mouse, across: &Across, made: &[Line]) {
        let now = self.graphed(|t| t.record().now_ms()).unwrap_or(0);
        if mouse.dragged_ms != 0.0 {
            self.simulation.graph.time.drag(mouse.dragged_ms, [across.from, across.to], now as f64);
            self.keep_graph_time();
        }
        if mouse.is_double {
            let graph = &mut self.simulation.graph;
            graph.time.go_to_now();
            graph.cursors = graph.before;
            return;
        }
        let Some((ms, place)) = mouse.clicked else { return };
        let at = (ms.max(0.0).round() as u64).min(now);
        let near = across.ms_of(NEAR).ceil() as u64;
        let rows = self.simulation_view().graph;
        let own = made.iter().filter(|l| l.place == place);
        let others = made.iter().filter(|l| l.place != place);
        let snapped = self.graphed(|t| {
            let edge = |l: &Line| nearest(t.row_of(rows.get(l.place)?)?, at).filter(|(off, _)| *off <= near);
            own.filter_map(edge).min().or_else(|| others.filter_map(edge).min()).map(|(_, ms)| ms)
        });
        let at = snapped.flatten().unwrap_or(at);
        let graph = &mut self.simulation.graph;
        graph.before = graph.cursors;
        graph.cursors = match graph.cursors {
            [Some(first), None] => [Some(first), Some(at)],
            [None, _] | [Some(_), Some(_)] => [Some(at), None],
        };
    }
}

impl App {
    /// Whether the graph shows the lines of a trial that was stopped.
    fn has_stopped_lines(&self) -> bool {
        !self.simulation.is_on && self.simulation.graph.over.is_some()
    }
}

impl Graph {
    fn high_in(&self, clear: Rect) -> f32 {
        self.high.min(clear.height() * MOST_PART).max(LEAST_HIGH.min(clear.height()))
    }
}

/// One row in `rect`: its name and what it shows, its line, its values and the cross.
fn one_row(
    ui: &mut egui::Ui, l: &Line, rect: Rect, across: &Across, cursors: [Option<u64>; 2], dragged: &mut Option<usize>, mouse: &mut Mouse,
) -> Option<Did> {
    let s = ecad_widgets::SHELL;
    let c32 = ecad_widgets::color;
    let id = egui::Id::unique(GRAPH).with((l.place, words::shown(l.row)));
    let mut did = None;
    ui.painter().hline(rect.x_range(), rect.bottom(), Stroke::new(line::HAIRLINE_PX, c32(s.line)));

    let name = Rect::from_min_max(rect.min, pos2(across.left - space::M, rect.bottom()));
    let r = ui.interact(name, id.with("name"), Sense::click_and_drag());
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Link, true, format!("{}, {}, {}", l.name, l.what, l.now)));
    if r.drag_started() {
        *dragged = Some(l.place);
    }
    if r.clicked() {
        did = Some(Did::GoTo(l.thing));
    }
    let is_held = *dragged == Some(l.place);
    let ink = if r.hovered() || is_held { s.accent_text } else { s.text };
    let title = ecad_widgets::table::cells::fitted(ui, &l.name, ui_type::BODY_EMPHASIS, c32(ink), name.width());
    let what = ecad_widgets::table::cells::fitted(ui, &l.what, ui_type::SMALL, c32(s.text_3), name.width());
    let top = pos2(name.left(), name.center().y - (title.size().y + what.size().y) / 2.0);
    let under = top + vec2(0.0, title.size().y);
    ui.painter().galley(top, title, c32(ink));
    ui.painter().galley(under, what, c32(s.text_3));
    r.on_hover_cursor(if is_held { egui::CursorIcon::Grabbing } else { egui::CursorIcon::PointingHand }).on_hover_text(format!(
        "{}, {}\n{}",
        l.name,
        l.what,
        tr!("simulation.graph.name_how")
    ));

    let plot = Rect::from_min_max(pos2(across.left, rect.top()), pos2(across.right, rect.bottom()));
    let r = ui.interact(plot, id.with("lines"), Sense::click_and_drag());
    if let Some(at) = r.interact_pointer_pos() {
        if r.double_clicked() {
            mouse.is_double = true;
        } else if r.clicked() {
            mouse.clicked = Some((across.ms(at.x), l.place));
        }
    }
    if r.dragged() {
        mouse.dragged_ms += across.ms_of(r.drag_delta().x);
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
    }
    let painter = ui.painter().with_clip_rect(plot.intersect(ui.clip_rect()));
    // The lines are made from a whole millisecond on.
    let begins = across.x(across.whole()[0] as f64);
    let inside = plot.y_range().shrink(INSIDE);
    let ink = if l.row == Shown::OnOff { s.ok } else { s.accent_text };
    for points in &l.traced.lines {
        let place = |p: &[f64; 2]| {
            let up = height(p[1], l.traced.range.unwrap_or_default()) as f32;
            pos2(begins + p[0] as f32, inside.max - up * inside.span())
        };
        painter.add(Shape::line(points.iter().map(place).collect(), Stroke::new(line::EMPHASIS_PX, c32(ink))));
    }
    for (cursor, ink) in cursors.iter().zip(cursor_inks()) {
        if let Some(ms) = cursor {
            painter.vline(across.x(*ms as f64), plot.y_range(), Stroke::new(line::SELECTED_PX, c32(ink)));
        }
    }

    let inks = cursor_inks();
    let values = [(l.now.as_str(), None), (l.at[0].as_str(), Some(inks[0])), (l.at[1].as_str(), Some(inks[1]))];
    for (i, (text, mark)) in values.into_iter().take(1 + cursors.iter().flatten().count()).enumerate() {
        let left = across.right + VALUE_W * i as f32;
        let g = ecad_widgets::table::cells::fitted(ui, text, ui_type::BODY_EMPHASIS, c32(s.text), VALUE_W - space::XXL);
        // The mark of its cursor stands before a value.
        if let Some(ink) = mark {
            let bar = Rect::from_center_size(pos2(left + space::XL, rect.center().y), vec2(line::EMPHASIS_PX, rect.height() - 2.0 * INSIDE));
            ui.painter().rect_filled(bar, 0.0, c32(ink));
        }
        // So the values of a cursor stand under one another, after their marks.
        let x = if mark.is_some() { left + space::XL + space::S } else { left + VALUE_W - g.size().x };
        ui.painter().galley(pos2(x, rect.center().y - g.size().y / 2.0), g, c32(s.text));
    }
    let cross = Rect::from_min_max(pos2(rect.right() - CROSS_W, rect.top()), rect.max);
    let off = tr!("simulation.graph.take_off", name = l.name.clone(), what = words::shown(l.row));
    if ui.put(cross, IconButton::new(Icon::Close, &off)).clicked() {
        did = Some(Did::Remove(l.place));
    }
    did
}

/// The scale of time: a faint line at each mark through the rows, and its time under them.
fn scale(ui: &egui::Ui, across: &Across, rows: [f32; 2], bottom: f32) {
    let s = ecad_widgets::SHELL;
    let font = ecad_widgets::fonts::font(ui.ctx(), ui_type::SMALL);
    let faint = Stroke::new(line::HAIRLINE_PX, ecad_widgets::color(s.line).gamma_multiply(ecad_widgets::tokens::fade::HALF));
    let ink = ecad_widgets::color(s.text_3);
    let galley = |words: &str| ui.painter().layout_no_wrap(words.to_string(), font.clone(), ink);
    for (mark, words) in marks(across.whole(), across.whole_width(), f64::from(APART), |words| f64::from(galley(words).size().x)) {
        let x = across.x(mark as f64);
        ui.painter().vline(x, rows[0]..=rows[1], faint);
        let words = galley(&words);
        ui.painter().galley(pos2(x, bottom - SCALE_H / 2.0) - words.size() / 2.0, words, ink);
    }
}
