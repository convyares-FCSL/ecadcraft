//! The drawing and edit tools of the symbol builder and of the title block editor: one [`Board`] for both.
//!
//! # Semantics
//! - The tools are the page's own ([`ecad_engine::sketch`]): they ask, show and do the same. The editor says what is drawn
//!   and takes what a tool made as one undo step ([`Drawn`]).
//! - With something selected, a tool that works on a selection does that and ends; with nothing selected it takes what is
//!   clicked and stays on.
//! - Select picks, drags what it picks, stretches it by its grips and selects by a window, as on a page.
//! - What only one editor has (a connection point, a field) is that editor's own.

use std::collections::BTreeSet;

use ecad_engine::sketch::{Asks, From, Made, Outcome, Piece, Sketch, Tool as Shared};
use ecad_model::{Primitive, Pt, TextHAlign, TextVAlign};
use ecad_text_macros::tr;
use ecad_widgets::control::TextEntry;
use ecad_widgets::tokens::{Icon, line, space, ui_type};
use eframe::egui::{self, Color32, Key, Modifiers, PointerButton, Pos2, Rect, Shape, Stroke, pos2, vec2};

use crate::AppError;

/// Stable ids (author ids).
pub const ENTRY: &str = "sketch.entry";
pub const PILL: &str = "sketch.pill";
/// A grip's half size, and how near a press takes hold of it, pixels.
const GRIP: f32 = 4.0;
const GRIP_NEAR: f32 = GRIP + 2.0;
/// The pill's height, and the width of what is typed in place.
const PILL_H: f32 = 40.0;
const ENTRY_WIDTH: f32 = 140.0;
/// How far down and to the right Duplicate puts its copies, and Shift with an arrow key moves, millimetres.
const STEP_MM: f64 = 5.0;

/// The tools of both editors.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tool {
    #[default]
    Select,
    Line,
    Polyline,
    Rectangle,
    Circle,
    Arc,
    Text,
    /// Symbol builder: a connection point, a slot for a device text, and the base point.
    Point,
    Slot,
    Origin,
    /// Title block editor: a field and a logo.
    Field,
    Logo,
    Move,
    Copy,
    Rotate,
    MirrorX,
    MirrorY,
    MirrorLine,
    Trim,
    Extend,
    AlignRow,
    AlignColumn,
    Array,
    Match,
    Fillet,
    Chamfer,
}

impl Tool {
    /// The Draw list.
    pub const DRAW: [Tool; 5] = [Tool::Line, Tool::Polyline, Tool::Rectangle, Tool::Circle, Tool::Arc];

    /// The Modify list.
    pub const MODIFY: [Tool; 14] = [
        Tool::Move,
        Tool::Copy,
        Tool::Rotate,
        Tool::MirrorX,
        Tool::MirrorY,
        Tool::MirrorLine,
        Tool::Trim,
        Tool::Extend,
        Tool::AlignRow,
        Tool::AlignColumn,
        Tool::Array,
        Tool::Match,
        Tool::Fillet,
        Tool::Chamfer,
    ];

    pub fn is_draw(self) -> bool {
        Tool::DRAW.contains(&self)
    }

    pub fn is_modify(self) -> bool {
        Tool::MODIFY.contains(&self)
    }

    /// The page's tool it is; `None` for Select and for what only one editor has.
    fn shared(self) -> Option<Shared> {
        Some(match self {
            Tool::Select | Tool::Text | Tool::Point | Tool::Slot | Tool::Origin | Tool::Field | Tool::Logo => return None,
            Tool::Line => Shared::Line,
            Tool::Polyline => Shared::Polyline,
            Tool::Rectangle => Shared::Rectangle,
            Tool::Circle => Shared::Circle,
            Tool::Arc => Shared::Arc,
            Tool::Move => Shared::Move,
            Tool::Copy => Shared::Copy,
            Tool::Rotate => Shared::Rotate,
            Tool::MirrorX => Shared::MirrorX,
            Tool::MirrorY => Shared::MirrorY,
            Tool::MirrorLine => Shared::MirrorLine,
            Tool::Trim => Shared::Trim,
            Tool::Extend => Shared::Extend,
            Tool::AlignRow => Shared::AlignRow,
            Tool::AlignColumn => Shared::AlignColumn,
            Tool::Array => Shared::Array,
            Tool::Match => Shared::Match,
            Tool::Fillet => Shared::Fillet,
            Tool::Chamfer => Shared::Chamfer,
        })
    }

    pub fn label(self) -> &'static str {
        match self {
            Tool::Select => tr!("commands.actions.select"),
            Tool::Line => tr!("commands.actions.line"),
            Tool::Polyline => tr!("commands.actions.polyline"),
            Tool::Rectangle => tr!("commands.actions.rectangle"),
            Tool::Circle => tr!("commands.actions.circle"),
            Tool::Arc => tr!("commands.actions.arc"),
            Tool::Text => tr!("commands.actions.text"),
            Tool::Point => tr!("library.builder.connection_point"),
            Tool::Slot => tr!("library.builder.text_slot"),
            Tool::Origin => tr!("library.builder.origin"),
            Tool::Field => tr!("title_blocks.inspector.field"),
            Tool::Logo => tr!("title_blocks.canvas.logo"),
            Tool::Move => tr!("commands.actions.move"),
            Tool::Copy => tr!("commands.actions.copy"),
            Tool::Rotate => tr!("commands.actions.rotate"),
            Tool::MirrorX => tr!("shell.ribbon.mirror_x"),
            Tool::MirrorY => tr!("shell.ribbon.mirror_y"),
            Tool::MirrorLine => tr!("commands.actions.mirror_in_a_line"),
            Tool::Trim => tr!("commands.actions.trim"),
            Tool::Extend => tr!("commands.actions.extend"),
            Tool::AlignRow => tr!("commands.actions.align_in_a_row"),
            Tool::AlignColumn => tr!("commands.actions.align_in_a_column"),
            Tool::Array => tr!("commands.actions.array"),
            Tool::Match => tr!("commands.actions.match_properties"),
            Tool::Fillet => tr!("library.edit_tools.fillet"),
            Tool::Chamfer => tr!("library.edit_tools.chamfer"),
        }
    }

    pub fn icon(self) -> Icon {
        match self {
            Tool::Select => Icon::Select,
            Tool::Line | Tool::Extend => Icon::Line,
            Tool::Polyline | Tool::Chamfer => Icon::Polyline,
            Tool::Rectangle => Icon::Rectangle,
            Tool::Circle => Icon::Circle,
            Tool::Arc | Tool::Fillet => Icon::Arc,
            Tool::Text => Icon::Text,
            Tool::Point => Icon::ConnectionPoint,
            Tool::Slot => Icon::TextSlot,
            Tool::Origin => Icon::Origin,
            Tool::Field => Icon::Table,
            Tool::Logo => Icon::Folder,
            Tool::Move => Icon::Move,
            Tool::Copy => Icon::Duplicate,
            Tool::Rotate => Icon::Rotate,
            Tool::MirrorX | Tool::MirrorY | Tool::MirrorLine => Icon::Mirror,
            Tool::Trim => Icon::Disconnect,
            Tool::AlignRow => Icon::TerminalBlock,
            Tool::AlignColumn => Icon::TerminalBlockPin,
            Tool::Array => Icon::DeviceGrid,
            Tool::Match => Icon::Properties,
        }
    }
}

/// What an editor draws on: its pieces, each known by its place in the list.
pub(crate) trait Drawn {
    fn pieces(&self) -> Vec<Piece>;

    /// Take what a tool made as the whole list, in one undo step: the new place of each.
    ///
    /// # Errors
    /// Why the editor can't hold it; nothing has changed.
    fn put(&mut self, made: Vec<Made>) -> Result<Vec<usize>, AppError>;

    /// Give piece `to` the look of piece `from`, in one undo step.
    ///
    /// # Errors
    /// One of them has none, or the two have different ones.
    fn give_look(&mut self, from: usize, to: usize) -> Result<(), AppError>;

    fn selected(&mut self) -> &mut BTreeSet<usize>;
    fn undo(&mut self) -> bool;
    fn redo(&mut self) -> bool;
}

/// Where an editor's millimetres are on the screen.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Place {
    /// The screen point of (0, 0).
    pub origin: Pos2,
    /// Pixels per millimetre.
    pub scale: f32,
}

impl Place {
    pub fn to_screen(self, p: Pt) -> Pos2 {
        pos2(self.origin.x + p.x as f32 * self.scale, self.origin.y - p.y as f32 * self.scale)
    }

    pub fn to_mm(self, p: Pos2) -> Pt {
        Pt::new(f64::from((p.x - self.origin.x) / self.scale), f64::from((self.origin.y - p.y) / self.scale))
    }
}

/// How clicks go to the grid in an editor.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Grid {
    pub mm: f64,
    /// To the shapes near the click too.
    pub shapes: bool,
    /// Lines run straight across or up; Shift turns that round.
    pub level: bool,
    /// The far corner of the sheet drawn on, whose edges a click goes to.
    pub sheet: Option<Pt>,
}

/// The colours of what is not drawn yet and of what is selected.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Inks {
    pub preview: Color32,
    pub selected: Color32,
    /// What a click would take off or add.
    pub going: Color32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Drag {
    /// The selection, from this point.
    Move(Pt),
    /// Grip `1` of piece `0`.
    Grip(usize, usize),
    /// A window from this corner.
    Window(Pt),
    /// The clicks of a tool: the press was one, the release is the next.
    Tool,
}

/// The tools at work in one editor.
#[derive(Debug, Default)]
pub struct Board {
    sketch: Sketch,
    /// The tool the sketch runs, and whether it started with a selection and so ends when it is done.
    running: Tool,
    once: bool,
    drag: Option<Drag>,
    /// What is typed for the tool.
    typed: Option<String>,
    /// The box it is typed in has the keyboard.
    focused: bool,
    /// The point a click means now, and whether it is a shape's own.
    pub cursor: Option<(Pt, bool)>,
    /// Why the last action did nothing, and where.
    said: Option<(String, Pt)>,
}

/// The number a text of keys starts with.
fn starts_a_value(t: &str) -> bool {
    t.starts_with(|c: char| c.is_ascii_digit() || matches!(c, '-' | '@' | '.' | '<'))
}

impl Board {
    /// Whether the tool was given something and waits for more.
    pub fn is_busy(&self) -> bool {
        self.sketch.is_busy()
    }

    /// Whether a value is being typed for the tool.
    pub fn is_typing(&self) -> bool {
        self.typed.is_some()
    }

    /// Why the last action did nothing, once.
    pub(crate) fn take_said(&mut self) -> Option<(String, Pt)> {
        self.said.take()
    }

    fn at(&self) -> Pt {
        self.cursor.map_or(Pt::new(0.0, 0.0), |(p, _)| p)
    }

    /// Bring it level with the editor: what is drawn, how large it is shown, and the tool.
    pub(crate) fn follow(&mut self, d: &mut dyn Drawn, tool: &mut Tool, place: Place, grid: Grid) {
        self.sketch.set_grid(grid.mm, grid.shapes);
        self.sketch.look_at(d.pieces());
        self.sketch.set_pixel(1.0 / f64::from(place.scale.max(1e-3)));
        if *tool == self.running {
            return;
        }
        self.sketch.stop();
        self.typed = None;
        self.apply(d, tool);
        self.running = *tool;
        if let Some(shared) = tool.shared() {
            let on: Vec<usize> = d.selected().iter().copied().collect();
            self.once = shared.takes_selected().is_some_and(|least| on.len() >= least);
            if !self.once {
                d.selected().clear();
            }
            self.sketch.look_at(d.pieces());
            self.sketch.start(shared, &on);
            self.apply(d, tool);
        }
    }

    /// Hand the editor what the tool made, and go on.
    fn apply(&mut self, d: &mut dyn Drawn, tool: &mut Tool) {
        if let Some(said) = self.sketch.take_said() {
            self.said = Some((crate::text::label(&said).to_string(), self.at()));
        }
        let Some(outcome) = self.sketch.take() else {
            // Refused on a selection: there is nothing to go on with.
            if self.once && !self.sketch.is_busy() && self.sketch.asks().is_none_or(|a| a == Asks::Piece) {
                self.end(tool);
            } else if let Some(shared) = self.running.shared().filter(|_| self.sketch.asks().is_none()) {
                self.sketch.start(shared, &[]);
            }
            return;
        };
        match outcome {
            Outcome::Drawn(made) => self.put(d, made, false),
            Outcome::Match(from, to) => {
                if let Err(e) = d.give_look(from, to) {
                    self.said = Some((e.to_string(), self.at()));
                }
            }
        }
        if self.once {
            self.end(tool);
        } else if let Some(shared) = self.running.shared() {
            self.sketch.look_at(d.pieces());
            self.sketch.start(shared, &[]);
        }
    }

    /// Back to Select.
    fn end(&mut self, tool: &mut Tool) {
        self.sketch.stop();
        (*tool, self.running, self.once, self.typed) = (Tool::Select, Tool::Select, false, None);
    }

    /// The editor's new list. What was selected stays so, or the copies are with `copies`.
    fn put(&mut self, d: &mut dyn Drawn, made: Vec<Made>, copies: bool) {
        let was = std::mem::take(d.selected());
        let picked: Vec<bool> = made
            .iter()
            .map(|m| match m.from {
                From::Kept(i) => !copies && was.contains(&i),
                From::Copy(_) => copies,
                From::New => false,
            })
            .collect();
        match d.put(made) {
            Ok(places) => *d.selected() = places.into_iter().zip(picked).filter(|(_, on)| *on).map(|(i, _)| i).collect(),
            Err(e) => {
                *d.selected() = was;
                self.said = Some((e.to_string(), self.at()));
            }
        }
    }

    /// The selected pieces with `change` made to each.
    fn change(&mut self, d: &mut dyn Drawn, change: impl Fn(&Piece) -> Primitive) {
        let on = d.selected().clone();
        let made = |(i, p): (usize, Piece)| Made { shape: if on.contains(&i) { change(&p) } else { p.shape }, from: From::Kept(i) };
        let made = d.pieces().into_iter().enumerate().map(made).collect();
        if !on.is_empty() {
            self.put(d, made, false);
        }
    }

    /// Delete what is selected.
    pub(crate) fn delete(&mut self, d: &mut dyn Drawn) {
        let on = d.selected().clone();
        if !on.is_empty() {
            let left = d.pieces().into_iter().enumerate().filter(|(i, _)| !on.contains(i));
            let made = left.map(|(i, p)| Made { from: From::Kept(i), shape: p.shape }).collect();
            self.put(d, made, false);
        }
    }

    /// Copy what is selected beside it.
    fn duplicate(&mut self, d: &mut dyn Drawn) {
        let on = d.selected().clone();
        let pieces = d.pieces();
        let copies = on.iter().filter_map(|i| Some(Made { from: From::Copy(*i), shape: pieces.get(*i)?.moved(Pt::new(STEP_MM, -STEP_MM)) }));
        let copies: Vec<Made> = copies.collect();
        if !copies.is_empty() {
            let kept = pieces.into_iter().enumerate().map(|(i, p)| Made { from: From::Kept(i), shape: p.shape });
            self.put(d, kept.chain(copies).collect(), true);
        }
    }

    /// Esc: what was begun is let go, then the tool ends, then the selection goes.
    pub(crate) fn escape(&mut self, d: &mut dyn Drawn, tool: &mut Tool) {
        self.said = None;
        self.drag = None;
        if self.typed.take().is_some() {
            return;
        }
        let busy = self.is_busy();
        if busy && !self.once {
            self.sketch.stop();
            self.apply(d, tool);
            if let Some(shared) = self.running.shared() {
                self.sketch.start(shared, &[]);
            }
        } else if *tool != Tool::Select {
            self.end(tool);
        } else {
            d.selected().clear();
        }
    }

    /// The keys of both editors, while the pointer is over one and nothing is typed. `edit`: whether it may be changed.
    pub(crate) fn keys(&mut self, ctx: &egui::Context, d: &mut dyn Drawn, tool: &mut Tool, grid: Grid, edit: bool) {
        if self.typed.is_some() {
            return;
        }
        let take = |m: Modifiers, k: Key| ctx.input_mut(|i| i.consume_key(m, k));
        if crate::shell::keys::take_escape(ctx) {
            self.escape(d, tool);
        }
        if !edit {
            return;
        }
        if take(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z) || take(Modifiers::COMMAND, Key::Y) {
            d.redo();
            d.selected().clear();
        }
        if take(Modifiers::COMMAND, Key::Z) {
            d.undo();
            d.selected().clear();
        }
        if self.is_busy() {
            // A letter that answers the tool is not the key of another.
            let letters = ctx.input(|i| i.events.iter().filter_map(option_key).collect::<Vec<_>>());
            for k in letters {
                if self.sketch.takes(k.name()) && take(Modifiers::NONE, k) {
                    self.sketch.typed(k.name());
                }
            }
            let value = ctx.input(|i| i.events.iter().find_map(|e| if let egui::Event::Text(t) = e { Some(t.clone()) } else { None }));
            self.typed = value.filter(|t| starts_a_value(t));
            if take(Modifiers::NONE, Key::Enter) {
                self.sketch.enter();
            }
            self.apply(d, tool);
            return;
        }
        if take(Modifiers::COMMAND, Key::D) {
            self.duplicate(d);
        }
        if take(Modifiers::NONE, Key::Delete) || take(Modifiers::NONE, Key::Backspace) {
            self.delete(d);
        }
        let step = |shift: bool| if shift { STEP_MM } else { grid.mm };
        for (key, x, y) in [(Key::ArrowLeft, -1.0, 0.0), (Key::ArrowRight, 1.0, 0.0), (Key::ArrowUp, 0.0, 1.0), (Key::ArrowDown, 0.0, -1.0)] {
            for (with, shift) in [(Modifiers::SHIFT, true), (Modifiers::NONE, false)] {
                if take(with, key) {
                    self.change(d, |p| p.moved(Pt::new(x * step(shift), y * step(shift))));
                }
            }
        }
        // The page's keys for the two that turn a thing round.
        for (key, turns) in [(Key::R, Tool::Rotate), (Key::X, Tool::MirrorX)] {
            if take(Modifiers::NONE, key) {
                *tool = turns;
            }
        }
    }

    /// The pointer on the editor: clicks and drags of Select and of the page's tools. `edit`: whether it may be changed.
    pub(crate) fn pointer(&mut self, ui: &egui::Ui, resp: &egui::Response, d: &mut dyn Drawn, tool: &mut Tool, place: Place, grid: Grid, edit: bool) {
        self.follow(d, tool, place, grid);
        let (shift, press, now) = ui.input(|i| (i.modifiers.shift, i.pointer.press_origin(), i.pointer.latest_pos()));
        let held = self.drag.is_some();
        let Some(raw) = resp.hover_pos().or(now.filter(|_| held)).map(|p| place.to_mm(p)) else {
            self.cursor = None;
            return;
        };
        let level = matches!(tool, Tool::Line | Tool::Polyline) && grid.level != shift;
        self.cursor = Some(self.snap(raw, grid, level));
        let press = press.map_or(raw, |p| place.to_mm(p));
        let clicked = resp.clicked_by(PointerButton::Primary);
        if clicked || resp.drag_started_by(PointerButton::Primary) {
            self.said = None;
        }
        if tool.shared().is_some() {
            if !edit {
                return;
            }
            if resp.drag_started_by(PointerButton::Primary) {
                self.drag = Some(Drag::Tool);
                let at = self.snap(press, grid, level).0;
                self.sketch.click(press, at);
                self.apply(d, tool);
            } else if clicked || (resp.drag_stopped_by(PointerButton::Primary) && self.drag.take().is_some()) {
                self.typed = None;
                self.sketch.click(raw, self.at());
                self.apply(d, tool);
            } else if resp.clicked_by(PointerButton::Secondary) {
                self.sketch.enter();
                self.apply(d, tool);
            }
            return;
        }
        if *tool == Tool::Select {
            self.select(resp, d, place, grid, (press, raw), shift, edit);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn select(&mut self, resp: &egui::Response, d: &mut dyn Drawn, place: Place, grid: Grid, (press, raw): (Pt, Pt), shift: bool, edit: bool) {
        if resp.clicked_by(PointerButton::Primary) {
            let hit = self.sketch.pick(raw);
            let on = d.selected();
            if !shift {
                on.clear();
            }
            if let Some(i) = hit
                && !on.remove(&i)
            {
                on.insert(i);
            }
        }
        if resp.drag_started_by(PointerButton::Primary) {
            let grip = grip_at(d, place, place.to_screen(press)).filter(|_| edit);
            self.drag = Some(match (grip, self.sketch.pick(press)) {
                (Some((i, g)), _) => Drag::Grip(i, g),
                (None, Some(i)) if edit => {
                    let on = d.selected();
                    if !on.contains(&i) {
                        if !shift {
                            on.clear();
                        }
                        on.insert(i);
                    }
                    Drag::Move(self.snap(press, grid, false).0)
                }
                _ => Drag::Window(press),
            });
        }
        if resp.drag_stopped_by(PointerButton::Primary)
            && let Some(drag) = self.drag.take()
        {
            let to = self.at();
            match drag {
                Drag::Move(from) if from != to => self.change(d, |p| p.moved(Pt::new(to.x - from.x, to.y - from.y))),
                Drag::Grip(_, g) => self.change(d, |p| p.stretched(g, to).unwrap_or_else(|| p.shape.clone())),
                Drag::Window(from) => {
                    if !shift {
                        d.selected().clear();
                    }
                    d.selected().extend(self.sketch.window(from, raw));
                }
                Drag::Move(_) | Drag::Tool => {}
            }
        }
    }

    /// The point a click at `raw` means, and whether it is a shape's.
    pub(crate) fn snap(&self, raw: Pt, grid: Grid, level: bool) -> (Pt, bool) {
        let (mut at, on_shape) = self.sketch.snap(raw, level);
        if let Some(far) = grid.sheet.filter(|_| !on_shape && grid.shapes) {
            for (v, raw, far) in [(&mut at.x, raw.x, far.x), (&mut at.y, raw.y, far.y)] {
                if (raw - far).abs() < grid.mm {
                    *v = far;
                }
            }
        }
        (at, on_shape)
    }

    /// Paint what is not drawn yet: the grips, what is dragged, what the tool shows, and the point a click means.
    pub(crate) fn paint(&self, ui: &egui::Ui, p: &egui::Painter, d: &mut dyn Drawn, place: Place, inks: Inks) {
        let pieces = d.pieces();
        let on = d.selected().clone();
        let thin = Stroke::new(line::SELECTED_PX, inks.preview);
        let show = |s: &Primitive, stroke: Stroke| paint_shape(p, place, s, stroke, true);
        let one = pieces.iter().enumerate().find(|(i, _)| on.len() == 1 && on.contains(i));
        if let Some((_, piece)) = one {
            for g in piece.grips() {
                let r = Rect::from_center_size(place.to_screen(g), egui::Vec2::splat(2.0 * GRIP));
                p.rect(
                    r,
                    1.0,
                    ecad_widgets::color(ecad_widgets::SHELL.on_accent),
                    Stroke::new(line::SELECTED_PX, inks.selected),
                    egui::StrokeKind::Middle,
                );
            }
        }
        let Some((at, on_shape)) = self.cursor else { return };
        match self.drag {
            Some(Drag::Move(from)) => {
                let by = Pt::new(at.x - from.x, at.y - from.y);
                pieces.iter().enumerate().filter(|(i, _)| on.contains(i)).for_each(|(_, piece)| show(&piece.moved(by), thin));
            }
            Some(Drag::Grip(i, g)) => {
                if let Some(s) = pieces.get(i).and_then(|piece| piece.stretched(g, at)) {
                    show(&s, thin);
                }
            }
            Some(Drag::Window(from)) => {
                if let Some(to) = ui.input(|i| i.pointer.latest_pos()) {
                    let fill = ecad_widgets::color(ecad_widgets::SHELL.accent_soft).gamma_multiply(ecad_widgets::tokens::fade::HALF);
                    let r = Rect::from_two_pos(place.to_screen(from), to);
                    p.rect(r, 0.0, fill, Stroke::new(line::HAIRLINE_PX, inks.selected), egui::StrokeKind::Inside);
                }
            }
            Some(Drag::Tool) | None => {}
        }
        if self.running.shared().is_none() {
            return;
        }
        for i in self.sketch.clicked() {
            if let Some(piece) = pieces.get(i) {
                paint_shape(p, place, &piece.shape, Stroke::new(line::EMPHASIS_PX, inks.selected), false);
            }
        }
        self.sketch.preview(at).iter().for_each(|s| show(s, thin));
        let raw = ui.input(|i| i.pointer.hover_pos()).map_or(at, |q| place.to_mm(q));
        self.sketch.going(raw).iter().for_each(|s| paint_shape(p, place, s, Stroke::new(line::EMPHASIS_PX, inks.going), false));
        if !matches!(self.sketch.asks(), Some(Asks::Piece | Asks::Second)) {
            let mark = Rect::from_center_size(place.to_screen(at), egui::Vec2::splat(if on_shape { 9.0 } else { 7.0 }));
            p.rect_stroke(
                mark,
                0.0,
                Stroke::new(if on_shape { line::EMPHASIS_PX } else { line::HAIRLINE_PX }, inks.preview),
                egui::StrokeKind::Middle,
            );
        }
    }

    /// What the tool waits for, in words, and the options that answer it too.
    fn words(&self) -> (String, Vec<String>) {
        let tool = self.running;
        let words = match self.sketch.asks() {
            Some(Asks::Canvas { words, options, .. }) => return (format!("{}: {}", tool.label(), crate::text::label(&words)), options),
            Some(Asks::Size) if tool == Tool::Fillet => tr!("library.edit_tools.radius"),
            Some(Asks::Size) => tr!("library.edit_tools.distance"),
            Some(Asks::Second) => match tool {
                Tool::AlignRow => tr!("sketch.align_row_second"),
                Tool::AlignColumn => tr!("sketch.align_column_second"),
                Tool::Match => tr!("sketch.match_second"),
                Tool::Chamfer => tr!("library.edit_tools.chamfer_click_second"),
                _ => tr!("library.edit_tools.fillet_click_second"),
            },
            _ => match tool {
                Tool::Move => tr!("library.edit_tools.move_click_what"),
                Tool::Copy => tr!("sketch.copy_click_what"),
                Tool::Rotate => tr!("library.edit_tools.rotate_click"),
                Tool::MirrorX => tr!("library.edit_tools.mirror_x_click"),
                Tool::MirrorY => tr!("library.edit_tools.mirror_y_click"),
                Tool::MirrorLine => tr!("sketch.mirror_line_click_what"),
                Tool::Trim => tr!("library.edit_tools.trim_click"),
                Tool::Extend => tr!("library.edit_tools.extend_click"),
                Tool::AlignRow | Tool::AlignColumn => tr!("sketch.align_first"),
                Tool::Array => tr!("library.edit_tools.array_click_what"),
                Tool::Match => tr!("sketch.match_first"),
                Tool::Chamfer => tr!("library.edit_tools.chamfer_click_first"),
                _ => tr!("library.edit_tools.fillet_click_first"),
            },
        };
        (words.to_string(), Vec::new())
    }

    /// The pill at the foot of `area` with what the tool waits for (`own`: the words of a tool only this editor has), and
    /// the box a value is typed in. Returns the pill's words.
    pub(crate) fn ask(&mut self, ui: &mut egui::Ui, area: Rect, place: Place, d: &mut dyn Drawn, tool: &mut Tool, own: Option<String>) -> String {
        let (words, options) = own.map_or_else(|| self.words(), |w| (w, Vec::new()));
        let mut answer = None;
        let s = ecad_widgets::SHELL;
        let font = ecad_widgets::style::ui_font(ui_type::BODY.size);
        let text = ui.painter().layout_no_wrap(words.clone(), font, ecad_widgets::color(s.text));
        // The chips' width is known once they were drawn.
        let id = egui::Id::unique(("sketch.pill.width", area.min.x as i32));
        let chips: f32 = if options.is_empty() { 0.0 } else { ui.data(|m| m.get_temp(id)).unwrap_or(0.0) };
        let w = (text.size().x + chips + 2.0 * space::L).min(area.width() - 2.0 * space::L);
        let r = Rect::from_center_size(pos2(area.center().x, area.bottom() - space::L - PILL_H / 2.0), vec2(w, PILL_H));
        ui.painter().rect_filled(r, 8.0, ecad_widgets::color(s.panel));
        ui.painter().rect_stroke(r, 8.0, Stroke::new(line::HAIRLINE_PX, ecad_widgets::color(s.line)), egui::StrokeKind::Inside);
        let at = pos2(r.left() + space::L, r.center().y - text.size().y / 2.0);
        let words_rect = Rect::from_min_size(at, text.size());
        ui.painter().galley(at, text, ecad_widgets::color(s.text));
        let label = ui.interact(words_rect, egui::Id::unique((PILL, area.min.x as i32)), egui::Sense::hover());
        label.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, words.clone()));
        ecad_widgets::prim::author_id(&label, PILL);
        if !options.is_empty() {
            let from = pos2(words_rect.right() + space::M, r.top());
            egui::Area::new(egui::Id::unique(("sketch.options", area.min.x as i32))).order(egui::Order::Foreground).fixed_pos(from).show(
                ui.ctx(),
                |ui| {
                    ui.set_height(PILL_H);
                    let row = ui.horizontal_centered(|ui| {
                        for o in &options {
                            if option_chip(ui, o) {
                                answer = Some(o.clone());
                            }
                        }
                    });
                    let width = row.response.rect.width() + space::M;
                    if (width - chips).abs() > 1.0 {
                        ui.data_mut(|m| m.insert_temp(id, width));
                        ui.ctx().request_repaint();
                    }
                },
            );
        }
        // Only something typed answers it: the box is there at once.
        if matches!(self.sketch.asks(), Some(Asks::Size | Asks::Canvas { typed: true, .. })) && self.typed.is_none() {
            self.typed = Some(String::new());
        }
        let hint = self.sketch.offered().filter(|h| !h.is_empty()).unwrap_or_else(|| self.words().0);
        let mut done = None;
        if let Some(text) = &mut self.typed {
            let at = self.cursor.map_or(area.center(), |(p, _)| place.to_screen(p)) + vec2(space::L, -space::XL);
            let at = ui.data_mut(|m| *m.get_temp_mut_or_insert_with(egui::Id::unique("sketch.entry.at"), || at));
            egui::Area::new(egui::Id::unique((ENTRY, area.min.x as i32))).order(egui::Order::Foreground).fixed_pos(at).show(ui.ctx(), |ui| {
                let e = TextEntry::new(text, &words).author_id(ENTRY).placeholder(&hint).width(ENTRY_WIDTH).show(ui);
                // The focus the box of the last question lost does not end this one.
                if e.lost_focus() && self.focused {
                    done = Some(!crate::shell::keys::escape_pressed(ui.ctx()));
                } else if !e.has_focus() {
                    e.request_focus();
                }
                self.focused = e.has_focus();
            });
        } else {
            self.focused = false;
            ui.data_mut(|m| m.remove::<Pos2>(egui::Id::unique("sketch.entry.at")));
        }
        if let Some(o) = answer {
            self.typed = None;
            self.sketch.typed(&o);
            self.apply(d, tool);
        } else if let Some(enter) = done {
            self.focused = false;
            let text = self.typed.take().unwrap_or_default();
            if enter {
                self.sketch.typed(&text);
                self.apply(d, tool);
            } else {
                self.escape(d, tool);
            }
        }
        words
    }
}

/// One option of what the tool asks; whether it was clicked.
fn option_chip(ui: &mut egui::Ui, option: &str) -> bool {
    let r = ecad_widgets::prim::Chip::new(crate::text::label(option)).show(ui).response;
    ecad_widgets::prim::author_id(&r, &format!("sketch.option.{}", option.to_lowercase()));
    r.clicked()
}

/// The letter key pressed, if `e` is one.
fn option_key(e: &egui::Event) -> Option<Key> {
    match e {
        egui::Event::Key { key, pressed: true, modifiers, .. } if modifiers.is_none() && (Key::A..=Key::Z).contains(key) => Some(*key),
        _ => None,
    }
}

/// The grip of the one selected piece at `at` on the screen.
fn grip_at(d: &mut dyn Drawn, place: Place, at: Pos2) -> Option<(usize, usize)> {
    let one = d.selected().first().copied().filter(|_| d.selected().len() == 1)?;
    let grips = d.pieces().get(one)?.grips();
    grips.iter().position(|g| place.to_screen(*g).distance(at) <= GRIP_NEAR).map(|g| (one, g))
}

// ---------------------------------------------------------------- painting

/// The points along an arc from `start` to `end` (counter-clockwise), for drawing and picking.
fn arc_points(c: Pt, r: f64, start: f64, end: f64) -> Vec<Pt> {
    let mut sweep = end - start;
    while sweep <= 0.0 {
        sweep += std::f64::consts::TAU;
    }
    let n = ((sweep / std::f64::consts::TAU) * 48.0).ceil().clamp(4.0, 96.0) as usize;
    (0..=n).map(|k| start + sweep * k as f64 / n as f64).map(|a| Pt::new(c.x + r * a.cos(), c.y + r * a.sin())).collect()
}

/// A polyline's run as straight pieces, its arcs in short ones; a closed one ends where it starts.
fn run_of(vertices: &[Pt], closed: bool, bulges: &ecad_model::Bulges) -> Vec<Pt> {
    let n = vertices.len();
    let mut out: Vec<Pt> = vertices.first().copied().into_iter().collect();
    for k in 0..if closed { n } else { n.saturating_sub(1) } {
        let (Some(a), Some(b)) = (vertices.get(k).copied(), vertices.get((k + 1) % n).copied()) else { continue };
        if let Some(Primitive::Arc { center, radius, start, end }) = ecad_model::geometry::geom::bulge_arc(a, b, bulges.at(k)) {
            let mut arc = arc_points(center, radius, start, end);
            // An arc runs counter-clockwise, whichever way the line does.
            if bulges.at(k) < 0.0 {
                arc.reverse();
            }
            out.extend(arc.into_iter().skip(1));
        } else {
            out.push(b);
        }
    }
    out
}

/// Paint `shape`; `dashed` for one that is not drawn yet.
pub(crate) fn paint_shape(p: &egui::Painter, place: Place, shape: &Primitive, stroke: Stroke, dashed: bool) {
    let run = |points: Vec<Pt>| {
        let points: Vec<Pos2> = points.into_iter().map(|q| place.to_screen(q)).collect();
        if dashed {
            p.extend(Shape::dashed_line(&points, stroke, 4.0, 3.0));
        } else {
            p.add(Shape::line(points, stroke));
        }
    };
    match shape {
        Primitive::Line { a, b } => run(vec![*a, *b]),
        Primitive::Polyline { vertices, closed, bulges } => run(run_of(vertices, *closed, bulges)),
        Primitive::Circle { center, radius } if dashed => run(arc_points(*center, *radius, 0.0, std::f64::consts::TAU)),
        Primitive::Circle { center, radius } => {
            p.circle_stroke(place.to_screen(*center), *radius as f32 * place.scale, stroke);
        }
        Primitive::Arc { center, radius, start, end } => run(arc_points(*center, *radius, *start, *end)),
        Primitive::Text { at, height, rotation, value, halign, valign, .. } => {
            paint_text(p, place.to_screen(*at), value, (*height as f32) * place.scale * 1.25, rotation.0, *halign, *valign, stroke.color);
        }
        Primitive::Point { at } if dashed => {
            p.circle_stroke(place.to_screen(*at), GRIP, stroke);
        }
        Primitive::Point { at } => {
            p.circle_filled(place.to_screen(*at), stroke.width.max(1.5), stroke.color);
        }
    }
}

/// Paint text `value` with its alignment point at `at` (screen), turned `rotation` radians counter-clockwise, `px` tall.
/// Returns its box on the screen, turned with it.
#[allow(clippy::too_many_arguments)]
pub(crate) fn paint_text(
    p: &egui::Painter, at: Pos2, value: &str, px: f32, rotation: f64, h: TextHAlign, v: TextVAlign, color: Color32,
) -> [Pos2; 4] {
    let galley = p.layout_no_wrap(value.to_string(), ecad_widgets::style::ui_font(px.max(4.0)), color);
    let size = galley.size();
    let dx = match h {
        TextHAlign::Left => 0.0,
        TextHAlign::Center => -size.x / 2.0,
        TextHAlign::Right => -size.x,
    };
    let dy = match v {
        TextVAlign::Baseline => -size.y * 0.8,
        TextVAlign::Bottom => -size.y,
        TextVAlign::Middle => -size.y / 2.0,
        TextVAlign::Top => 0.0,
    };
    let a = -(rotation as f32);
    let (sn, cs) = a.sin_cos();
    let turn = |x: f32, y: f32| at + vec2(x * cs - y * sn, x * sn + y * cs);
    let off = turn(dx, dy);
    p.add(egui::epaint::TextShape::new(off, galley, color).with_angle(a));
    [turn(dx, dy), turn(dx + size.x, dy), turn(dx + size.x, dy + size.y), turn(dx, dy + size.y)]
}
