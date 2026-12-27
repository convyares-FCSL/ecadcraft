//! The page's drawing and edit tools on shapes that are on no page: a symbol or a title block being drawn.
//!
//! # Semantics
//! - A [`Sketch`] holds a drawing of its own and runs the canvas's commands on it, so a tool asks the same, shows the same
//!   and does the same as on a page.
//! - The editor owns what is drawn. It shows the sketch its [`Piece`]s ([`Sketch::look_at`]), starts a [`Tool`] and gives it
//!   clicks and typed words; what the tool made comes back once, as the whole list after it ([`Sketch::take`]).
//! - With pieces selected a tool works on those, as on a page. With none, the first click names the piece; for Move and
//!   Copy it is the base point too.
//! - Line, Trim and Extend end after each change; the editor starts the tool again, so it stays on.
//! - A [`Piece`] that is a box (a field, a table) stays an upright rectangle and is picked anywhere inside.

use std::sync::{Arc, Mutex, PoisonError};

use ecad_canvas::doc::{Common, Drawing, EntityKind, Handle};
use ecad_canvas::ext::{Commit, DocumentOwner, Source, Verdict};
use ecad_canvas::geom::{Bounds2, Vec2};
use ecad_canvas::{Input, Session, View, grips, pick, snap};
use ecad_model::{Primitive, Pt};
use serde_json::{Value, json};

use crate::ProjectError;
use crate::convert::{kind_for_primitive, primitive_from};

/// A drawing or edit tool.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    Line,
    Polyline,
    Rectangle,
    Circle,
    Arc,
    Move,
    Copy,
    /// A quarter turn anticlockwise about the middle, taken to the grid.
    Rotate,
    /// Left and right change places.
    MirrorX,
    /// Top and bottom change places.
    MirrorY,
    MirrorLine,
    Trim,
    Extend,
    AlignRow,
    AlignColumn,
    Array,
    /// The editor gives the look of one piece to another ([`Outcome::Match`]).
    Match,
    Fillet,
    Chamfer,
}

impl Tool {
    /// The canvas's command, for a tool that asks by it.
    fn command(self) -> Option<&'static str> {
        Some(match self {
            Tool::Line => "line",
            Tool::Polyline => "pline",
            Tool::Rectangle => "rectang",
            Tool::Circle => "circle",
            Tool::Arc => "arc",
            Tool::Move => "move",
            Tool::Copy => "copy",
            Tool::MirrorLine => "mirror",
            Tool::Trim => "trim",
            Tool::Extend => "extend",
            Tool::Array => "array",
            _ => return None,
        })
    }

    /// How many selected pieces it takes at least to work on them; `None` for a tool that asks for its own.
    pub fn takes_selected(self) -> Option<usize> {
        match self {
            Tool::Move | Tool::Copy | Tool::Rotate | Tool::MirrorX | Tool::MirrorY | Tool::MirrorLine | Tool::Array => Some(1),
            Tool::AlignRow | Tool::AlignColumn => Some(2),
            _ => None,
        }
    }
}

/// One thing drawn.
#[derive(Debug, Clone, PartialEq)]
pub struct Piece {
    pub shape: Primitive,
    /// It is a box with something in it: `shape` is its outline.
    pub is_box: bool,
}

impl Piece {
    pub fn shape(shape: Primitive) -> Piece {
        Piece { shape, is_box: false }
    }

    /// The box from `lo` to `hi`.
    pub fn boxed(lo: Pt, hi: Pt) -> Piece {
        let vertices = vec![lo, Pt::new(hi.x, lo.y), hi, Pt::new(lo.x, hi.y)];
        Piece { shape: Primitive::Polyline { vertices, closed: true, bulges: ecad_model::Bulges::STRAIGHT }, is_box: true }
    }

    /// Where dragging takes hold of it.
    pub fn grips(&self) -> Vec<Pt> {
        kind_for_primitive(&self.shape).grips().into_iter().map(pt).collect()
    }

    /// It with grip `index` dragged to `to`; `None` when nothing sensible would be left.
    pub fn stretched(&self, index: usize, to: Pt) -> Option<Primitive> {
        let kind = kind_for_primitive(&self.shape);
        let now = match grips::upright_rectangle(&kind).filter(|_| self.is_box) {
            Some(rectangle) => grips::stretch_rectangle(rectangle, index, vec(to)),
            None => grips::stretch_grip(&kind, index, vec(to), false),
        };
        tidied(&now?)
    }

    /// It moved by `by`.
    pub fn moved(&self, by: Pt) -> Primitive {
        ecad_electrical::symbols::commands::shifted(&self.shape, Pt::new(-by.x, -by.y))
    }

    fn bounds(&self) -> Option<(Pt, Pt)> {
        ecad_model::geometry::geom::extents(std::slice::from_ref(&self.shape))
    }
}

/// Where a piece of the new list came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum From {
    /// It is the piece that had this place.
    Kept(usize),
    /// It is a copy of it.
    Copy(usize),
    New,
}

/// A piece of the new list.
#[derive(Debug, Clone, PartialEq)]
pub struct Made {
    pub from: From,
    pub shape: Primitive,
}

/// What a tool did.
#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    /// What is drawn now: the pieces that are left in their order, then the new ones.
    Drawn(Vec<Made>),
    /// The look of the first piece goes to the second.
    Match(usize, usize),
}

/// What the running tool waits for.
#[derive(Debug, Clone, PartialEq)]
pub enum Asks {
    /// The canvas's own question, with the options that answer it too.
    Canvas {
        words: String,
        options: Vec<String>,
        /// Only something typed answers it.
        typed: bool,
    },
    /// A click on a piece.
    Piece,
    /// A click on the second piece.
    Second,
    /// The radius, or how far back a chamfer starts.
    Size,
}

/// Remembers which shape a copy came from.
#[derive(Default)]
struct Copies(Vec<(Handle, Handle)>);

impl DocumentOwner for Copies {
    fn commit(&mut self, _s: &mut Session, c: &Commit<'_>) -> Verdict {
        self.0.extend(c.provenance.iter().filter_map(|p| match p.source {
            Source::Entity(from) => Some((p.new, from)),
            Source::Clipboard { .. } => None,
        }));
        Verdict::Accept
    }
    fn undo(&mut self, _s: &mut Session, _uid: u64) -> ecad_canvas::Result<Option<String>> {
        Ok(None)
    }
    fn redo(&mut self, _s: &mut Session, _uid: u64) -> ecad_canvas::Result<Option<String>> {
        Ok(None)
    }
    fn save(&mut self, _s: &mut Session, _uid: u64, _path: Option<&str>, _save_as: bool) -> ecad_canvas::Result<Value> {
        Ok(Value::Null)
    }
    fn is_unsaved(&self) -> bool {
        false
    }
    fn close_needs_prompt(&self, _uid: u64) -> bool {
        false
    }
    fn closed(&mut self, _s: &mut Session, _uid: u64) -> bool {
        true
    }
    fn recover(&mut self, _s: &mut Session) {}
    fn label(&self) -> String {
        "the sketch".into()
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

/// The tools at work on the pieces of one editor.
pub struct Sketch {
    s: Session,
    copies: Arc<Mutex<Copies>>,
    pieces: Vec<Piece>,
    /// The shape of each piece.
    handles: Vec<Handle>,
    tool: Option<Tool>,
    /// The first piece clicked, for a tool that takes two.
    first: Option<(usize, Pt)>,
    /// The sides of the corner to round or cut.
    corner: Option<[(usize, Pt); 2]>,
    /// The tool was given something.
    given: bool,
    done: Option<Outcome>,
    said: Option<String>,
}

impl std::fmt::Debug for Sketch {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Sketch").field("tool", &self.tool).field("pieces", &self.pieces.len()).finish_non_exhaustive()
    }
}

impl Default for Sketch {
    fn default() -> Self {
        let mut sketch = Sketch {
            s: Session::empty(),
            copies: Arc::default(),
            pieces: Vec::new(),
            handles: Vec::new(),
            tool: None,
            first: None,
            corner: None,
            given: false,
            done: None,
            said: None,
        };
        sketch.draw();
        sketch
    }
}

fn vec(p: Pt) -> Vec2 {
    Vec2::new(p.x, p.y)
}

fn pt(p: Vec2) -> Pt {
    Pt::new(p.x, p.y)
}

/// A coordinate without the last digits a turn or a cut leaves on it (`5.000000000000001`).
fn tidy(p: &mut Pt) {
    for v in [&mut p.x, &mut p.y] {
        *v = (*v * 1e9).round() / 1e9 + 0.0;
    }
}

/// The editor's shape for the canvas's.
fn tidied(kind: &EntityKind) -> Option<Primitive> {
    let mut p = primitive_from(kind)?;
    match &mut p {
        Primitive::Line { a, b } => [a, b].into_iter().for_each(tidy),
        Primitive::Polyline { vertices, .. } => vertices.iter_mut().for_each(tidy),
        Primitive::Circle { center: at, .. } | Primitive::Arc { center: at, .. } | Primitive::Text { at, .. } | Primitive::Point { at } => tidy(at),
    }
    Some(p)
}

/// Options that have no meaning here: a shape has no width of its own.
const NO_WIDTH: [&str; 2] = ["Halfwidth", "Width"];

/// Pixels of the view the reach of a click is given for.
const VIEW_PX: f64 = 1000.0;

impl Sketch {
    /// A new drawing of the pieces.
    fn draw(&mut self) {
        let mut d = Drawing::new_metric();
        self.handles = self.pieces.iter().map(|p| d.add(Common::default(), kind_for_primitive(&p.shape))).collect();
        let settings = std::mem::take(&mut self.s.settings);
        self.s = Session::empty();
        self.s.settings = settings;
        self.s.open_drawing(d, "", None);
        self.copies = Arc::default();
        if let Ok(uid) = self.s.state().map(|st| st.uid) {
            self.s.ext.bind(uid, self.copies.clone());
        }
    }

    /// Show it what is drawn now. When that is not what the running tool started from, the tool starts again.
    pub fn look_at(&mut self, pieces: Vec<Piece>) {
        if pieces != self.pieces {
            self.pieces = pieces;
            self.draw();
            if let Some(tool) = self.tool {
                self.start(tool, &[]);
            }
        }
    }

    /// How many millimetres one pixel shows: how far a click reaches follows from it.
    pub fn set_pixel(&mut self, mm: f64) {
        self.s.viewport_px = (VIEW_PX, VIEW_PX);
        if let Ok(st) = self.s.state_mut() {
            st.set_view_quiet(View { center: Vec2::ZERO, height: mm * VIEW_PX });
        }
    }

    fn reach(&self) -> f64 {
        self.s.pixel_size() * self.s.settings.aperture.max(1.0)
    }

    /// The tool that runs.
    pub fn tool(&self) -> Option<Tool> {
        self.tool
    }

    /// Whether the running tool was given something and waits for more.
    pub fn is_busy(&self) -> bool {
        self.given
    }

    /// The pieces clicked so far, for a tool that takes two.
    pub fn clicked(&self) -> Vec<usize> {
        self.corner.map_or_else(|| self.first.iter().map(|f| f.0).collect(), |sides| sides.iter().map(|s| s.0).collect())
    }

    // ------------------------------------------------------------ looking

    /// The point a click at `raw` means: a shape's end, middle, centre or crossing in reach, else the nearest point of the
    /// grid. The second is whether it is a shape's. `level`: a line goes straight across or up from its last point.
    pub fn snap(&self, raw: Pt, level: bool) -> (Pt, bool) {
        let base = self.s.current_prompt().filter(|p| !p.corner && !p.distance).and_then(|p| p.base).filter(|_| level);
        let raw = vec(raw);
        let look = snap::Look { cursor: raw, aperture: self.reach(), osmode: self.s.settings.osmode, base: None, deferred: false };
        let hit = self.s.doc().ok().and_then(|d| snap::osnap(d, &look)).map(|h| h.point);
        let at = hit.unwrap_or_else(|| snap::grid_snap(raw, self.s.settings.snapunit, Vec2::ZERO, 0.0));
        (pt(base.map_or(at, |from| snap::ortho(from, at))), hit.is_some())
    }

    /// The piece under `raw`: the last drawn of those there.
    pub fn pick(&self, raw: Pt) -> Option<usize> {
        let near = self.reach();
        let hit = self.s.doc().map(|d| pick::pick_all(d, vec(raw), near)).unwrap_or_default();
        let inside = |p: &Piece| p.is_box && p.bounds().is_some_and(|(lo, hi)| raw.x >= lo.x && raw.x <= hi.x && raw.y >= lo.y && raw.y <= hi.y);
        self.pieces.iter().zip(&self.handles).rposition(|(p, h)| hit.contains(h) || inside(p))
    }

    /// The pieces a window from `a` to `b` selects: drawn to the right those inside it, to the left those it touches too.
    pub fn window(&self, a: Pt, b: Pt) -> Vec<usize> {
        let took = self.s.doc().map(|d| pick::select_window(d, Bounds2::new(vec(a), vec(b)), b.x < a.x)).unwrap_or_default();
        self.handles.iter().enumerate().filter(|(_, h)| took.contains(h)).map(|(i, _)| i).collect()
    }

    /// What the running tool waits for.
    pub fn asks(&self) -> Option<Asks> {
        let tool = self.tool?;
        if self.corner.is_some() {
            return Some(Asks::Size);
        }
        if tool.command().is_none() {
            return Some(if self.first.is_some() { Asks::Second } else { Asks::Piece });
        }
        let p = self.s.current_prompt()?;
        if p.accept.select {
            return Some(Asks::Piece);
        }
        let words = p.message.trim().trim_end_matches(':').to_string();
        let options = p.keywords.into_iter().filter(|k| !NO_WIDTH.contains(&k.as_str())).collect();
        Some(Asks::Canvas { words, typed: !p.accept.point, options })
    }

    /// The value Enter alone answers with, when there is one.
    pub fn offered(&self) -> Option<String> {
        self.s.current_prompt()?.default
    }

    /// What a click at `cursor` would draw, with what the tool drew so far.
    pub fn preview(&self, cursor: Pt) -> Vec<Primitive> {
        let drawn = self.s.doc().map(|d| d.model.iter().filter(|e| !self.handles.contains(&e.handle)).map(|e| e.kind.clone()).collect::<Vec<_>>());
        let next = self.s.preview(vec(cursor)).into_iter().map(|e| e.kind);
        drawn.unwrap_or_default().into_iter().chain(next).filter_map(|k| primitive_from(&k)).collect()
    }

    /// The part of the piece under `raw` a click there would take off or add.
    pub fn going(&self, raw: Pt) -> Vec<Primitive> {
        if !matches!(self.tool, Some(Tool::Trim | Tool::Extend)) {
            return Vec::new();
        }
        let Some(h) = self.pick(raw).and_then(|i| self.handles.get(i)) else { return Vec::new() };
        self.s.highlight(*h, vec(raw)).unwrap_or_default().iter().filter_map(|e| primitive_from(&e.kind)).collect()
    }

    // ------------------------------------------------------------ doing

    /// Start `tool`, on the pieces `on` or on what is clicked next.
    pub fn start(&mut self, tool: Tool, on: &[usize]) {
        if self.s.prompting() {
            self.s.cancel();
        }
        if self.s.doc().is_ok_and(|d| d.model.len() != self.handles.len()) {
            self.draw();
        }
        (self.tool, self.first, self.corner, self.given) = (Some(tool), None, None, false);
        let on = if tool.takes_selected().is_some_and(|least| on.len() >= least) { on } else { &[] };
        match tool {
            _ if tool.command().is_none() => {
                if !on.is_empty() {
                    self.at_once(tool, on);
                }
            }
            _ => {
                self.s.set_selection(on.iter().filter_map(|i| self.handles.get(*i)).copied().collect());
                if let Some(command) = tool.command()
                    && let Err(e) = self.s.start(command)
                {
                    self.said = Some(e.to_string());
                }
            }
        }
    }

    /// End the running tool. What it drew so far stays.
    pub fn stop(&mut self) {
        let asked = self.asked();
        if self.s.prompting() {
            self.s.cancel();
        }
        self.settle(&asked);
        (self.tool, self.first, self.corner, self.given) = (None, None, None, false);
        self.said = None;
    }

    /// A click at `raw`, which means the point `at`.
    pub fn click(&mut self, raw: Pt, at: Pt) {
        let Some(tool) = self.tool else { return };
        self.said = None;
        if tool.command().is_none() {
            if let Some(i) = self.pick(raw) {
                self.click_piece(tool, i, raw);
            }
            return;
        }
        let accept = self.s.current_prompt().map(|p| p.accept);
        if accept.is_some_and(|a| a.select) {
            let Some(h) = self.pick(raw).and_then(|i| self.handles.get(i)).copied() else { return };
            self.give(Input::Pick(vec![h]));
            self.give(Input::Enter);
            if matches!(tool, Tool::Move | Tool::Copy) {
                self.give(Input::Point(vec(at)));
            }
        } else {
            let names_a_piece = matches!(tool, Tool::Trim | Tool::Extend);
            if names_a_piece && self.pick(raw).is_none() {
                return;
            }
            self.give(Input::Point(vec(if names_a_piece { raw } else { at })));
        }
    }

    /// A click on piece `i` for a tool that is not one of the canvas's prompts.
    fn click_piece(&mut self, tool: Tool, i: usize, raw: Pt) {
        self.given = true;
        match (tool, self.first) {
            (Tool::Rotate | Tool::MirrorX | Tool::MirrorY, _) => self.at_once(tool, &[i]),
            (_, None) => self.first = Some((i, raw)),
            (Tool::Match, Some((from, _))) => self.done = Some(Outcome::Match(from, i)),
            (Tool::Fillet | Tool::Chamfer, Some(first)) => self.corner = Some([first, (i, raw)]),
            (_, Some((first, _))) if first != i => self.at_once(tool, &[first, i]),
            _ => {}
        }
    }

    /// Something typed for the running tool: a number, a point, one of the options, or nothing for what is offered.
    pub fn typed(&mut self, text: &str) {
        self.said = None;
        if let Some(sides) = self.corner {
            // Nothing typed: nothing done.
            if !text.trim().is_empty() {
                self.cut_corner(sides, text);
            }
            (self.first, self.corner, self.given) = (None, None, false);
            return;
        }
        if !self.s.prompting() {
            return;
        }
        if text.trim().is_empty() {
            return self.give(Input::Enter);
        }
        let asked = self.asked();
        self.given = true;
        if let Err(e) = self.s.cmdline(text) {
            self.said = Some(e.to_string());
        }
        self.settle(&asked);
    }

    /// Enter: the tool ends where it can go on for ever, or takes what is offered.
    pub fn enter(&mut self) {
        if self.s.prompting() && self.given {
            self.give(Input::Enter);
        }
    }

    /// Whether `letter` is one of the options of what is asked, and so is not the key of a tool.
    pub fn takes(&self, letter: &str) -> bool {
        self.given
            && self.s.current_prompt().is_some_and(|p| !p.accept.select && p.match_keyword(letter).is_some_and(|k| !NO_WIDTH.contains(&k.as_ref())))
    }

    /// What the tool did, once.
    pub fn take(&mut self) -> Option<Outcome> {
        self.done.take()
    }

    /// Why the last click or word did nothing, once.
    pub fn take_said(&mut self) -> Option<String> {
        self.said.take()
    }

    fn give(&mut self, input: Input) {
        let asked = self.asked();
        self.given = true;
        if let Err(e) = self.s.input(input) {
            self.said = Some(e.to_string());
        }
        self.settle(&asked);
    }

    /// Where the messages are now, and the question the next answer is for.
    fn asked(&self) -> (u64, Option<String>) {
        (self.s.log_mark(), self.s.current_prompt().map(|p| p.message))
    }

    /// After an answer: a tool that changes one thing at a time ends with it, and what an ended tool made is kept.
    fn settle(&mut self, (mark, question): &(u64, Option<String>)) {
        let one_each = matches!(self.tool, Some(Tool::Line | Tool::Trim | Tool::Extend));
        if one_each && self.s.prompting() && self.changed() {
            let _ = self.s.input(Input::Enter);
        }
        let again = self.s.current_prompt().is_none_or(|p| Some(p.message) == *question);
        if !self.changed() && again && self.said.is_none() {
            // It asks the same again, or ended with nothing done: what the command answered is why.
            let why =
                self.s.log_since(*mark).iter().rev().find(|l| !l.starts_with(['*', '>']) && !l.starts_with("Command:") && !l.ends_with(" found"));
            self.said = why.cloned();
        }
        if !self.s.prompting() {
            self.given = false;
            if self.changed() {
                self.keep();
            }
        }
    }

    /// Whether the drawing is no longer the pieces.
    fn changed(&self) -> bool {
        let Ok(d) = self.s.doc() else { return false };
        d.model.len() != self.handles.len()
            || self.pieces.iter().zip(&self.handles).any(|(p, h)| d.entity(*h).is_none_or(|e| e.kind != kind_for_primitive(&p.shape)))
    }

    /// The new list, or why the editor can't hold it.
    fn keep(&mut self) {
        match self.list() {
            Ok(made) => self.done = Some(Outcome::Drawn(made)),
            Err(e) => self.said = Some(e.to_string()),
        }
        // The editor says what is drawn next.
        self.draw();
    }

    fn list(&self) -> Result<Vec<Made>, ProjectError> {
        let d = self.s.doc().map_err(|e| ProjectError::refused(e.to_string()))?;
        let copies = self.copies.lock().unwrap_or_else(PoisonError::into_inner);
        let piece = |h: Handle| self.handles.iter().position(|x| *x == h);
        let of = |h: Handle| match (piece(h), copies.0.iter().find(|(new, _)| *new == h).and_then(|(_, from)| piece(*from))) {
            (Some(i), _) => From::Kept(i),
            (None, Some(i)) => From::Copy(i),
            (None, None) => From::New,
        };
        let mut out = Vec::with_capacity(d.model.len());
        for e in d.model.iter() {
            let from = of(e.handle);
            let was_box = matches!(from, From::Kept(i) | From::Copy(i) if self.pieces.get(i).is_some_and(|p| p.is_box));
            if was_box && grips::upright_rectangle(&e.kind).is_none() {
                return Err(ProjectError::refused("A box with something in it stays a rectangle."));
            }
            // What the tool left alone stays as it is, to the last digit.
            let same = matches!(from, From::Kept(i) if self.pieces.get(i).is_some_and(|p| kind_for_primitive(&p.shape) == e.kind));
            let kept = if let From::Kept(i) = from { self.pieces.get(i).filter(|_| same) } else { None };
            let shape = kept.map(|p| p.shape.clone()).or_else(|| tidied(&e.kind));
            let shape = shape.ok_or(ProjectError::refused("The shape this makes can't be kept here."))?;
            out.push(Made { from, shape });
        }
        Ok(out)
    }

    /// Turn, mirror or line up pieces at once.
    fn at_once(&mut self, tool: Tool, on: &[usize]) {
        let handles: Vec<String> = on.iter().filter_map(|i| self.handles.get(*i)).map(|h| h.hex()).collect();
        let shapes: Vec<Primitive> = on.iter().filter_map(|i| self.pieces.get(*i)).map(|p| p.shape.clone()).collect();
        let Some((lo, hi)) = ecad_model::geometry::geom::extents(&shapes) else { return };
        // About the middle, on the grid: what was on the grid is on it after.
        let unit = self.s.settings.snapunit;
        let c = snap::grid_snap(Vec2::new((lo.x + hi.x) / 2.0, (lo.y + hi.y) / 2.0), unit, Vec2::ZERO, 0.0);
        let flip = |to: Vec2| ("mirror", json!({"handles": handles, "p1": [c.x, c.y], "p2": [to.x, to.y], "erase": true}));
        let (command, params) = match tool {
            Tool::Rotate => ("rotate", json!({"handles": handles, "base": [c.x, c.y], "angle": 90})),
            Tool::MirrorX => flip(c + Vec2::Y),
            Tool::MirrorY => flip(c + Vec2::X),
            Tool::AlignRow => ("lineup", json!({"handles": handles, "to": "row"})),
            Tool::AlignColumn => ("lineup", json!({"handles": handles, "to": "column"})),
            _ => return,
        };
        self.run(command, &params);
        (self.first, self.given) = (None, false);
    }

    /// Round the corner of two sides, or cut it off.
    fn cut_corner(&mut self, [(a, p), (b, q)]: [(usize, Pt); 2], size: &str) {
        let Some(size) = ecad_canvas::session::parse_distance(&size.trim().replace(',', ".")).filter(|x| *x >= 0.0) else {
            self.said = Some("Type a length in millimetres.".into());
            return;
        };
        let (Some(h1), Some(h2)) = (self.handles.get(a), self.handles.get(b)) else { return };
        let mut params = json!({"h1": h1.hex(), "p1": [p.x, p.y], "h2": h2.hex(), "p2": [q.x, q.y]});
        let (command, key) = if self.tool == Some(Tool::Fillet) { ("fillet", "radius") } else { ("chamfer", "d1") };
        params[key] = json!(size);
        self.run(command, &params);
    }

    /// Run a command from its parameters.
    fn run(&mut self, command: &str, params: &Value) {
        match self.s.execute(command, params) {
            Ok(_) if self.changed() => self.keep(),
            Ok(_) => {}
            Err(e) => self.said = Some(e.to_string()),
        }
    }

    /// The grid clicks and what is turned go to, in millimetres, and whether a click takes to the shapes near it too.
    pub fn set_grid(&mut self, mm: f64, to_shapes: bool) {
        self.s.settings.snapunit = Vec2::new(mm, mm);
        self.s.settings.osmode = if to_shapes { ecad_canvas::Settings::default().osmode } else { 0 };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(x: f64, y: f64) -> Pt {
        Pt::new(x, y)
    }

    fn line(a: (f64, f64), b: (f64, f64)) -> Primitive {
        Primitive::Line { a: at(a.0, a.1), b: at(b.0, b.1) }
    }

    fn sketch(pieces: &[Piece]) -> Sketch {
        let mut s = Sketch::default();
        s.look_at(pieces.to_vec());
        s.set_pixel(0.1);
        s.set_grid(2.5, true);
        s
    }

    fn click(s: &mut Sketch, x: f64, y: f64) {
        s.click(at(x, y), at(x, y));
    }

    fn made(s: &mut Sketch) -> Vec<(From, Primitive)> {
        match s.take() {
            Some(Outcome::Drawn(m)) => m.into_iter().map(|m| (m.from, m.shape)).collect(),
            other => panic!("nothing drawn: {other:?}, {:?}, {:?}", s.said, s.asks()),
        }
    }

    #[test]
    fn a_line_is_trimmed_at_the_one_that_crosses_it_and_a_corner_rounded_or_cut() {
        let cross = [line((0.0, 0.0), (20.0, 0.0)), line((10.0, -5.0), (10.0, 5.0))];
        let mut s = sketch(&cross.clone().map(Piece::shape));
        s.start(Tool::Trim, &[]);
        assert!(!s.going(at(15.0, 0.0)).is_empty(), "the part that goes is shown first");
        click(&mut s, 15.0, 0.0);
        assert_eq!(made(&mut s), vec![(From::Kept(0), line((0.0, 0.0), (10.0, 0.0))), (From::Kept(1), cross[1].clone())]);

        let corner = [line((0.0, 0.0), (20.0, 0.0)), line((20.0, 0.0), (20.0, 20.0))];
        for tool in [Tool::Fillet, Tool::Chamfer] {
            let mut s = sketch(&corner.clone().map(Piece::shape));
            s.start(tool, &[]);
            click(&mut s, 5.0, 0.0);
            click(&mut s, 20.0, 15.0);
            assert_eq!(s.asks(), Some(Asks::Size));
            s.typed("5");
            let m = made(&mut s);
            assert_eq!(m[..2], [(From::Kept(0), line((0.0, 0.0), (15.0, 0.0))), (From::Kept(1), line((20.0, 5.0), (20.0, 20.0)))]);
            assert_eq!(m[2].0, From::New);
            assert_eq!(matches!(m[2].1, Primitive::Arc { .. }), tool == Tool::Fillet);
        }
    }

    #[test]
    fn a_piece_is_turned_and_mirrored_about_its_middle_on_the_grid() {
        let slope = [Piece::shape(line((0.0, 0.0), (10.0, 5.0)))];
        let after = |tool| {
            let mut s = sketch(&slope);
            s.start(tool, &[0]);
            made(&mut s).remove(0).1
        };
        assert_eq!(after(Tool::Rotate), line((7.5, -2.5), (2.5, 7.5)));
        assert_eq!(after(Tool::MirrorX), line((10.0, 0.0), (0.0, 5.0)));
        assert_eq!(after(Tool::MirrorY), line((0.0, 5.0), (10.0, 0.0)));
    }

    #[test]
    fn a_copy_names_what_it_was_made_from() {
        let two = [Piece::shape(line((0.0, 0.0), (10.0, 0.0))), Piece::boxed(at(20.0, 0.0), at(30.0, 5.0))];
        // With nothing selected the first click is the piece and the base point; it goes on until Enter.
        let mut s = sketch(&two);
        s.start(Tool::Copy, &[]);
        click(&mut s, 25.0, 2.5);
        click(&mut s, 25.0, 12.5);
        click(&mut s, 25.0, 22.5);
        assert!(s.take().is_none());
        s.enter();
        let m = made(&mut s);
        assert_eq!(m.iter().map(|m| m.0).collect::<Vec<_>>(), [From::Kept(0), From::Kept(1), From::Copy(1), From::Copy(1)]);
        assert_eq!(m[3].1, Piece::boxed(at(20.0, 20.0), at(30.0, 25.0)).shape);
        // An array asks for its rows and columns, as on a page.
        s.look_at(two.to_vec());
        s.start(Tool::Array, &[0]);
        for word in ["Rectangular", "1", "3", "15"] {
            s.typed(word);
        }
        assert_eq!(made(&mut s)[3], (From::Copy(0), line((30.0, 0.0), (40.0, 0.0))));
    }

    #[test]
    fn a_box_stays_a_rectangle() {
        let two = [Piece::boxed(at(0.0, 0.0), at(20.0, 10.0)), Piece::shape(line((10.0, -5.0), (10.0, 15.0)))];
        let mut s = sketch(&two);
        assert_eq!(s.pick(at(3.0, 3.0)), Some(0), "picked anywhere inside");
        s.start(Tool::Trim, &[]);
        click(&mut s, 15.0, 0.0);
        assert!(s.take().is_none());
        assert!(s.take_said().is_some(), "it says why");
        assert_eq!(two[0].stretched(4, at(30.0, 20.0)), Some(Piece::boxed(at(0.0, 0.0), at(30.0, 20.0)).shape));
    }

    #[test]
    fn the_drawing_tools_draw_what_they_show() {
        let mut s = sketch(&[]);
        s.start(Tool::Line, &[]);
        click(&mut s, 0.0, 0.0);
        assert_eq!(s.preview(at(5.0, 0.0)), [line((0.0, 0.0), (5.0, 0.0))]);
        assert_eq!(s.snap(at(9.0, 1.4), true).0, at(10.0, 0.0), "level");
        click(&mut s, 5.0, 0.0);
        assert_eq!(made(&mut s), [(From::New, line((0.0, 0.0), (5.0, 0.0)))]);
        for (tool, clicks) in [(Tool::Rectangle, 2), (Tool::Circle, 2), (Tool::Arc, 3)] {
            s.look_at(Vec::new());
            s.start(tool, &[]);
            for at in [(0.0, 0.0), (10.0, 5.0), (20.0, 0.0)].into_iter().take(clicks) {
                click(&mut s, at.0, at.1);
            }
            assert_eq!(made(&mut s).len(), 1, "{tool:?}");
        }
        s.start(Tool::Polyline, &[]);
        for x in [0.0, 5.0, 10.0] {
            click(&mut s, x, x);
        }
        assert!(s.takes("C"), "Close is an option now");
        assert!(!s.takes("W"), "a shape has no width");
        assert_eq!(s.take_said(), None, "nothing was refused");
        s.enter();
        assert_eq!(made(&mut s).len(), 1);
    }
}
