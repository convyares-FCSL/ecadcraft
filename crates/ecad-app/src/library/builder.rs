//! The builder's main view and tool strip: the symbol on an empty grid,
//! `sheet.sheet` ground, `sheet.grid` dots every 2.5 mm and a heavier dot every 5 mm, the origin
//! as a `sheet.ink_2` cross; connection points as `sheet.connection_point` rings with their key,
//! text slots as samples in `sheet.ink_2` in a dashed `sheet.placement_preview` box with an anchor
//! dot; offers dashed. The tools: Select (V), Draw (D: Line, Polyline, Rectangle, Circle,
//! Arc), Modify (M), both the page's ([`crate::sketch`]), Text (T), Connection point (C), Text slot (S), Origin (O).
//!
//! The draft is drawn and edited here; nothing reaches the project until Save.

use ecad_model::geometry::units::Radians;
use ecad_model::{Primitive, Pt, TextHAlign, TextVAlign};
use ecad_text_macros::tr;
use ecad_widgets::control::TextEntry;
use ecad_widgets::tokens::{Icon, size, space};
use eframe::egui::{self, Align2, Color32, Key, Pos2, Rect, Shape, Stroke, pos2, vec2};

use crate::library::draft::{self, Draft, GRID_MM, Picked, TEXT_MM};
use crate::library::review::Review;
use crate::library::sides::{self, Side};
use crate::sketch::{Board, Drawn, Grid, Inks, Place, paint_shape, paint_text};
use ecad_electrical::symbols::offers::{Offer, on_point_grid};

/// Clicks go to the drawing grid and to the shapes near them.
const GRID: Grid = Grid { mm: GRID_MM, shapes: true, level: false, sheet: None };
/// A point's square handle.
const HANDLE: f32 = 7.0;
/// The hint card in the corner, and the card shown on an empty canvas.
const HINT_CARD: egui::Vec2 = egui::vec2(400.0, 80.0);
const EMPTY_CARD: egui::Vec2 = egui::vec2(420.0, 110.0);
/// How far above its point a text typed in place starts.
const ENTRY_RISE: f32 = 10.0;
/// Where what is typed in place starts, from its point.
const LABEL_OFFSET: egui::Vec2 = egui::vec2(10.0, 8.0);

/// The width of a text or label typed in place on the canvas.
const ENTRY_WIDTH: f32 = 140.0;

/// Stable ids (author ids); the builder's own is its area's id.
pub(crate) const BUILDER: &str = "library.builder";
pub const CANVAS: &str = "library.builder.canvas";
pub(crate) const BREADCRUMB: &str = "library.builder.breadcrumb";
pub(crate) const HINT: &str = "library.builder.hint";
pub const BACK: &str = "library.builder.back";
pub(crate) const ENTRY: &str = "library.builder.entry";
pub(crate) const VERSION_NEWEST: &str = "library.builder.version.newest";
pub(crate) const VERSION_SHOWN: &str = "library.builder.version.shown";
/// The empty state's hint.
pub const EMPTY_HINT: &str = "Draw the symbol, then add connection points and a tag slot";

/// Symbol outline weight, millimetres.
pub(crate) const OUTLINE_MM: f64 = 0.35;
/// The origin cross's arms (`ecad.builder-origin`), millimetres.
pub(crate) const ORIGIN_ARM_MM: f64 = 4.0;
/// A connection point's ring (`sheet.connection_point`), pixels across.
pub const RING_PX: f32 = 8.0;
/// How near a click must be to pick or snap, pixels.
pub(crate) const PICK_PX: f32 = 8.0;
/// Zoom limits, pixels per millimetre (print size is about 3.78).
pub(crate) const MIN_SCALE: f32 = 2.0;
pub(crate) const MAX_SCALE: f32 = 60.0;
/// The scale a new builder opens at: a 2.5 mm grid 25 px apart.
pub(crate) const START_SCALE: f32 = 10.0;

pub use crate::sketch::Tool;

/// A strip button: its stable id (author id), key and tooltip.
pub struct StripButton {
    pub name: &'static str,
    pub key: Key,
    pub tip: &'static str,
}

/// The strip's buttons, in order.
pub const STRIP: [StripButton; 7] = [
    StripButton { name: "library.builder.tool.select", key: Key::V, tip: "Select (V)" },
    StripButton { name: "library.builder.tool.draw", key: Key::D, tip: "Draw (D)" },
    StripButton { name: "library.builder.tool.modify", key: Key::M, tip: "Modify (M)" },
    StripButton { name: "library.builder.tool.text", key: Key::T, tip: "Text (T)" },
    StripButton { name: "library.builder.tool.point", key: Key::C, tip: "Connection point (C)" },
    StripButton { name: "library.builder.tool.slot", key: Key::S, tip: "Text slot (S)" },
    StripButton { name: "library.builder.tool.origin", key: Key::O, tip: "Origin (O)" },
];

/// Editing an older version than the newest asks first.
#[derive(Debug, Clone, PartialEq)]
pub struct AskVersion {
    pub newest: ecad_model::DefinitionId,
    pub shown: u64,
    pub newest_seq: u64,
}

/// What is being typed in place.
#[derive(Debug, Clone, PartialEq)]
pub enum Entry {
    /// A new text at this point.
    Text(Pt),
    /// Point `n`'s default label ("Adds point 3. Label?").
    Label(usize),
}

/// The builder's state between frames.
#[derive(Debug)]
pub struct Builder {
    pub draft: Draft,
    pub tool: Tool,
    /// The Draw button's last tool.
    pub draw_tool: Tool,
    /// The Modify button's last tool.
    pub modify_tool: Tool,
    /// The page's tools, on the symbol.
    pub board: Board,
    /// The text the Slot tool places (a chip).
    pub slot_text: String,
    /// Millimetres at the view's centre, and pixels per millimetre.
    pub center: Pt,
    pub scale: f32,
    /// The offer whose question is shown.
    offer: Option<usize>,
    /// Typing in place: what, and the text so far.
    pub entry: Option<(Entry, String)>,
    /// A refusal at the cursor: the words and where.
    pub at_cursor: Option<(String, Pt)>,
    /// Save's refusal, shown above the buttons.
    pub refusal: Option<String>,
    /// The review in the drawer, after Save of an edit.
    pub review: Option<Review>,
    pub ask_version: Option<AskVersion>,
    /// Cancel of a changed draft asks: "Discard the draft of …?".
    pub ask_discard: bool,
    /// The intent line's text last frame (tests read it).
    pub intent: String,
    /// Whose list of tools is open: Draw's or Modify's.
    pub flyout: Option<&'static str>,
    /// A Details field to focus next frame (a Missing row's button).
    pub focus: Option<&'static str>,
    /// Which side of the symbol is shown.
    pub side: Side,
    /// The position How it works shows it in.
    pub position: usize,
    /// The tag on the front that Panel shows, as a layout of the project writes it.
    pub(crate) front_tag: Option<ecad_engine::panel::draw::TagOnFront>,
    /// Numbers as they are typed, until they read.
    pub typed: std::collections::BTreeMap<&'static str, String>,
    fitted: bool,
}

impl Builder {
    pub fn new(draft: Draft) -> Self {
        Builder {
            draft,
            tool: Tool::Select,
            draw_tool: Tool::Line,
            modify_tool: Tool::Move,
            board: Board::default(),
            slot_text: "tag".into(),
            center: Pt::new(0.0, 0.0),
            scale: START_SCALE,
            offer: None,
            entry: None,
            at_cursor: None,
            refusal: None,
            review: None,
            ask_version: None,
            ask_discard: false,
            intent: String::new(),
            flyout: None,
            focus: None,
            side: Side::Symbol,
            position: 0,
            front_tag: None,
            typed: Default::default(),
            fitted: false,
        }
    }

    /// Pick a tool: what was being drawn is dropped.
    pub fn set_tool(&mut self, tool: Tool) {
        if self.draft.fixed_drawing() && (tool.is_draw() || tool.is_modify() || tool == Tool::Text || tool == Tool::Point || tool == Tool::Origin) {
            self.at_cursor = Some((tr!("library.builder.a_promoted_drawing_keeps_its_shapes").into(), Pt::new(0.0, 0.0)));
            return;
        }
        // A tool draws the symbol.
        self.side = Side::Symbol;
        self.tool = tool;
        if tool.is_draw() {
            self.draw_tool = tool;
        }
        if tool.is_modify() {
            self.modify_tool = tool;
        }
        // What a tool changes may be selected first.
        if tool != Tool::Select && !tool.is_modify() {
            self.draft.selected.clear();
        }
        if tool == Tool::Slot {
            let (used, choices) = (self.draft.used_slot_texts(), self.draft.slot_choices());
            let mut free = choices.iter().filter(|(t, _, _)| !used.contains(t));
            if !free.clone().any(|(t, _, _)| *t == self.slot_text)
                && let Some((t, _, _)) = free.next()
            {
                self.slot_text = (*t).to_string();
            }
        }
        self.entry = None;
    }

    /// The words at the foot for Select and the builder's own tools; `None` for the page's, which ask for themselves.
    fn own_words(&self) -> Option<String> {
        Some(match self.tool {
            Tool::Select => match self.draft.selected_one() {
                Some(Picked::Slot(_)) => tr!("library.builder.drag_to_move_the_slot_r").into(),
                None if self.draft.selected.is_empty() => tr!("library.builder.click_a_shape_point_or_slot").into(),
                _ => tr!("library.builder.drag_to_move_it_delete_removes").into(),
            },
            Tool::Text => tr!("library.builder.text_click_where_it_starts_then").into(),
            Tool::Point => match &self.entry {
                Some((Entry::Label(i), _)) => {
                    let key = self.draft.shape.points.get(*i).map_or(String::new(), |p| p.key.to_string());
                    tr!("library.builder.adds_point_key_label_enter_keeps", key = key.to_string())
                }
                _ => tr!(
                    "library.builder.adds_point_draft_click_on_the",
                    draft = self.draft.next_point_key().to_string(),
                    grid = draft::fmt_mm(ecad_electrical::symbols::graphics::POINT_GRID_MM).to_string()
                ),
            },
            Tool::Slot => {
                tr!("library.builder.text_slot_click_where_the_slot", slot_text = (draft::slot_label(&self.slot_text)).to_string())
            }
            Tool::Origin => tr!("library.builder.origin_click_the_symbol_s_base").into(),
            _ => return None,
        })
    }

    // ------------------------------------------------------------ view

    /// Where the drawing's millimetres are in `rect`.
    pub fn place(&self, rect: Rect) -> Place {
        let c = rect.center();
        Place { origin: pos2(c.x - self.center.x as f32 * self.scale, c.y + self.center.y as f32 * self.scale), scale: self.scale }
    }

    /// Where millimetre point `p` is drawn in `rect`.
    pub fn to_screen(&self, rect: Rect, p: Pt) -> Pos2 {
        self.place(rect).to_screen(p)
    }

    fn to_mm(&self, rect: Rect, p: Pos2) -> Pt {
        self.place(rect).to_mm(p)
    }

    /// Fit the draft in the view once (a made or edited symbol opens with all of it shown).
    fn fit(&mut self, rect: Rect) {
        self.fitted = true;
        let Some((lo, hi)) = bounds(&self.draft) else { return };
        self.center = Pt::new((lo.x + hi.x) / 2.0, (lo.y + hi.y) / 2.0);
        let (w, h) = ((hi.x - lo.x).max(10.0) as f32, (hi.y - lo.y).max(10.0) as f32);
        let s = ((rect.width() * 0.6) / w).min((rect.height() * 0.6) / h);
        if s.is_finite() {
            self.scale = s.clamp(MIN_SCALE, 20.0);
        }
    }

    /// The offer at `at` (millimetres).
    fn offer_at(&self, at: Pt) -> Option<usize> {
        let near = f64::from(PICK_PX / self.scale);
        self.draft.shape.offers.iter().position(|o| match o {
            Offer::Point { at: p } => p.dist(at) <= near,
            Offer::Slot { at: p, .. } => p.dist(at) <= near * 2.0,
        })
    }

    /// A click at `at` with a tool only the builder has.
    fn click(&mut self, at: Pt) {
        match self.tool {
            Tool::Text => self.entry = Some((Entry::Text(at), String::new())),
            Tool::Point => match self.draft.add_point(at) {
                Ok(i) => self.entry = Some((Entry::Label(i), String::new())),
                Err(e) => self.at_cursor = Some((e.to_string(), at)),
            },
            Tool::Slot => match self.draft.add_slot(&self.slot_text.clone(), at) {
                Ok(i) => {
                    self.draft.select(Picked::Slot(i));
                    self.tool = Tool::Select;
                }
                Err(e) => self.at_cursor = Some((e.to_string(), at)),
            },
            Tool::Origin => {
                self.draft.set_origin(at);
                self.center = Pt::new(self.center.x - at.x, self.center.y - at.y);
                self.tool = Tool::Select;
            }
            _ => {}
        }
    }

    /// The typed text is done (Enter).
    fn commit_entry(&mut self) {
        let Some((e, text)) = self.entry.take() else { return };
        match e {
            Entry::Text(at) if !text.trim().is_empty() => self.draft.add_graphic(Primitive::Text {
                at,
                height: TEXT_MM,
                rotation: Radians(0.0),
                value: text.trim().chars().take(200).collect(),
                halign: TextHAlign::Left,
                valign: TextVAlign::Baseline,
                width: None,
            }),
            Entry::Label(i) => self.draft.set_label(i, &text),
            Entry::Text(_) => {}
        }
    }

    /// The builder's keys while the pointer is over it and nothing is typed.
    ///
    /// Taken by the shell's key pass (`shell::keys`), which runs before the page view's hidden frame:
    /// otherwise the page view's own Ctrl+Z and Ctrl+Y would take the keys first.
    pub fn keys(&mut self, ctx: &egui::Context) {
        if self.entry.is_some() || self.board.is_typing() || self.ask_version.is_some() {
            return;
        }
        let take = |m: egui::Modifiers, k: Key| ctx.input_mut(|i| i.consume_key(m, k));
        if self.side != Side::Symbol {
            if take(egui::Modifiers::COMMAND, Key::Z) {
                self.draft.undo();
            }
            if take(egui::Modifiers::COMMAND, Key::Y) {
                self.draft.redo();
            }
            return;
        }
        // A slot turns about its own place, and steps its alignment.
        if let Some(Picked::Slot(i)) = self.draft.selected_one().filter(|_| self.tool == Tool::Select) {
            if take(egui::Modifiers::NONE, Key::R) {
                self.draft.turn_slot(i);
            }
            if take(egui::Modifiers::NONE, Key::H) {
                self.draft.step_align(i, true);
            }
            if take(egui::Modifiers::NONE, Key::V) {
                self.draft.step_align(i, false);
                return;
            }
        }
        self.board.keys(ctx, &mut self.draft, &mut self.tool, GRID, true);
        self.at_cursor = self.board.take_said().or(self.at_cursor.take());
        if self.board.is_busy() {
            return;
        }
        for (b, tool) in STRIP.iter().zip([Tool::Select, self.draw_tool, self.modify_tool, Tool::Text, Tool::Point, Tool::Slot, Tool::Origin]) {
            if take(egui::Modifiers::NONE, b.key) {
                // D again steps through the Draw tools, M through the Modify tools.
                let of: &[Tool] = if b.key == Key::D {
                    &Tool::DRAW
                } else if b.key == Key::M {
                    &Tool::MODIFY
                } else {
                    &[]
                };
                let next = of.iter().position(|t| *t == self.tool).and_then(|i| of.get((i + 1) % of.len()));
                let tool = next.copied().unwrap_or(tool);
                self.set_tool(tool);
            }
        }
    }
}

/// What the builder's view asks of the window.
#[derive(Debug, Clone, PartialEq)]
pub enum Act {
    /// Back to the page the builder was opened from.
    Back,
    /// Edit that version instead (the older-version question).
    EditVersion(ecad_model::DefinitionId),
}

// ---------------------------------------------------------------- geometry helpers

/// A text's box (rough: 0.6 of its height per character), in its own frame.
fn text_size(value: &str, height: f64) -> (f64, f64) {
    (value.chars().count() as f64 * height * 0.6, height)
}

/// The draft's extent, if it has anything.
fn bounds(d: &Draft) -> Option<(Pt, Pt)> {
    let made = d.made().graphics.into_iter().map(|g| g.shape);
    let shapes: Vec<Primitive> = d.pieces().into_iter().map(|p| p.shape).chain(made).collect();
    ecad_model::geometry::geom::extents(&shapes)
}

/// The height a slot's sample is drawn at: the tag's size for the tag, the label size else.
pub(crate) fn slot_height(text: &str) -> f64 {
    if text == "tag" { 3.5 } else { 2.5 }
}

// ---------------------------------------------------------------- painting

fn c32(c: ecad_model::palette::Color) -> Color32 {
    ecad_widgets::color(c)
}

fn dashed_poly(p: &egui::Painter, pts: &[Pos2], stroke: Stroke) {
    let mut closed = pts.to_vec();
    if let Some(f) = pts.first() {
        closed.push(*f);
    }
    p.extend(Shape::dashed_line(&closed, stroke, 4.0, 3.0));
}

fn dashed_ring(p: &egui::Painter, c: Pos2, r: f32, stroke: Stroke) {
    let pts: Vec<Pos2> = (0..=24).map(|k| (k as f32) * std::f32::consts::TAU / 24.0).map(|a| c + vec2(r * a.cos(), r * a.sin())).collect();
    p.extend(Shape::dashed_line(&pts, stroke, 2.5, 2.0));
}

/// What is being made, and where from.
fn title(b: &Builder) -> (String, String) {
    match &b.draft.source {
        draft::Source::Edit { version, builtin, .. } => (
            tr!("library.builder.editing_draft", draft = b.draft.shown_name().to_string()),
            if *builtin {
                tr!("library.builder.a_built_in_your_edit_is").to_string()
            } else {
                tr!("library.builder.library_draft_v_version", draft = b.draft.shown_name().to_string(), version = version.to_string())
            },
        ),
        draft::Source::Make { page_number, .. } => (
            tr!("library.builder.make_symbol_from_a_selection").to_string(),
            tr!("library.builder.from_page_page_number_nothing_is", page_number = page_number.to_string()),
        ),
        draft::Source::Promote { tag, .. } => {
            (tr!("commands.actions.make_symbol").to_string(), tr!("library.builder.from_the_drawing_of_tag_its", tag = tag.to_string()))
        }
        draft::Source::New => {
            (tr!("commands.actions.new_symbol").to_string(), tr!("library.builder.library_draft", draft = b.draft.shown_name().to_string()))
        }
    }
}

/// The card at the top left: what is being made, where from, and Back. Where it is.
fn card(ui: &mut egui::Ui, rect: Rect, b: &Builder, acts: &mut Vec<Act>) -> Rect {
    let shell = ecad_widgets::SHELL;
    let (title, crumb) = title(b);
    let back = matches!(b.draft.source, draft::Source::Make { .. } | draft::Source::Promote { .. })
        || matches!(&b.draft.source, draft::Source::Edit { rep: Some(_), .. });
    let card = Rect::from_min_size(rect.min + vec2(space::L, space::L), vec2(HINT_CARD.x.min(rect.width() - 2.0 * space::L), HINT_CARD.y));
    ui.scope_builder(egui::UiBuilder::new().max_rect(card), |ui| {
        egui::Frame::new()
            .fill(c32(shell.panel))
            .stroke(Stroke::new(ecad_widgets::tokens::line::HAIRLINE_PX, c32(shell.line)))
            .corner_radius(8.0)
            .inner_margin(egui::Margin::same(space::M as i8))
            .show(ui, |ui| {
                ui.set_width(card.width() - 2.0 * space::M);
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(&title)
                            .font(ecad_widgets::style::ui_font(ecad_widgets::tokens::ui_type::TITLE.size))
                            .strong()
                            .color(c32(shell.text)),
                    );
                    if back {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let r = ui.add(
                                ecad_widgets::prim::Button::new(tr!("library.builder.back_to_the_page"))
                                    .kind(ecad_widgets::prim::Kind::Quiet)
                                    .small(),
                            );
                            ecad_widgets::prim::author_id(&r, BACK);
                            if r.clicked() {
                                acts.push(Act::Back);
                            }
                        });
                    }
                });
                let r = ui.label(egui::RichText::new(&crumb).color(c32(shell.text_2)));
                ecad_widgets::prim::author_id(&r, BREADCRUMB);
            })
            .response
            .rect
    })
    .inner
}

/// The paper square the symbol is drawn on, centred in the canvas `rect`.
pub(crate) fn paper_rect(rect: Rect) -> Rect {
    let side = (rect.width().min(rect.height()) - 2.0 * PAPER_MARGIN).max(160.0);
    Rect::from_center_size(rect.center(), vec2(side, side))
}

/// The dark canvas round the paper square, px.
pub(crate) const PAPER_MARGIN: f32 = 110.0;

/// Draws the builder in `rect` and acts on its input; what it asks of the window. `labels`: its points' labels as a page
/// writes them ([`Draft::point_labels`]).
pub fn show(
    ui: &mut egui::Ui, rect: Rect, b: &mut Builder, labels: &[draft::PointLabelAt], sheet: &ecad_model::palette::Sheet, writable: bool,
) -> Vec<Act> {
    let _ = writable;
    let mut acts = Vec::new();
    if b.side != Side::Symbol {
        sides::show(ui, rect, b, sheet);
        let card = card(ui, rect, b, &mut acts);
        sides::tabs(ui, rect, card, b);
        return acts;
    }
    let whole = rect;
    let rect = sides::drawing_rect(rect, &b.draft);
    sides::results(ui, whole, rect, b, sheet);
    if !b.fitted {
        b.fit(rect);
    }
    let p = ui.painter_at(rect);
    let shell = ecad_widgets::SHELL;
    // The drawing area is a sheet of paper on the dark canvas.
    p.rect_filled(rect, 0.0, c32(shell.bg));
    let paper = paper_rect(rect);
    p.rect_filled(paper, 0.0, c32(sheet.sheet));
    let resp = ui.interact(rect, egui::Id::unique(CANVAS), egui::Sense::click_and_drag());
    ecad_widgets::prim::author_id(&resp, CANVAS);

    // Zoom about the cursor, pan with the middle button.
    if let Some(hover) = resp.hover_pos() {
        let scroll = ui.input(|i| i.smooth_scroll_delta.y + i.zoom_delta().ln() * 200.0);
        if scroll.abs() > 0.0 {
            let before = b.to_mm(rect, hover);
            b.scale = (b.scale * (scroll / 400.0).exp()).clamp(MIN_SCALE, MAX_SCALE);
            let after = b.to_mm(rect, hover);
            b.center = Pt::new(b.center.x + before.x - after.x, b.center.y + before.y - after.y);
        }
    }
    if resp.dragged_by(egui::PointerButton::Middle) {
        let d = resp.drag_delta();
        b.center = Pt::new(b.center.x - f64::from(d.x / b.scale), b.center.y + f64::from(d.y / b.scale));
    }

    // The grid: 2.5 mm dots, 5 mm heavier (ecad.builder-grid-minor/-major).
    let grid = c32(sheet.grid);
    let lo = b.to_mm(rect, rect.left_bottom());
    let hi = b.to_mm(rect, rect.right_top());
    let pitch = GRID_MM as f32 * b.scale;
    let step = if pitch >= 6.0 { GRID_MM } else { GRID_MM * 2.0 * ((6.0 / pitch).ceil() as f64) };
    let (i0, i1) = ((lo.x / step).floor() as i64, (hi.x / step).ceil() as i64);
    let (j0, j1) = ((lo.y / step).floor() as i64, (hi.y / step).ceil() as i64);
    if (i1 - i0).saturating_mul(j1 - j0) < 40_000 {
        for i in i0..=i1 {
            for j in j0..=j1 {
                let q = Pt::new(i as f64 * step, j as f64 * step);
                let major = on_point_grid(q);
                let at = b.to_screen(rect, q);
                if paper.contains(at) {
                    p.circle_filled(at, if major { 1.25 } else { 0.6 }, grid);
                }
            }
        }
    }

    // The origin cross (ecad.builder-origin).
    let ink2 = c32(sheet.ink_2);
    let o = b.to_screen(rect, Pt::new(0.0, 0.0));
    let arm = (ORIGIN_ARM_MM as f32) * b.scale;
    let os = Stroke::new((0.18 * b.scale).max(1.0), ink2);
    p.line_segment([o - vec2(arm, 0.0), o + vec2(arm, 0.0)], os);
    p.line_segment([o - vec2(0.0, arm), o + vec2(0.0, arm)], os);

    let ink = c32(sheet.ink);
    let sel = c32(sheet.selection);
    let preview = c32(sheet.placement_preview);
    let outline = Stroke::new(((OUTLINE_MM as f32) * b.scale).max(1.0), ink);
    for (i, g) in b.draft.shape.graphics.iter().enumerate() {
        let st = Stroke::new(outline.width, sides::ink_of(&b.draft.shape, i, ink));
        let st = if b.draft.is_selected(Picked::Graphic(i)) { Stroke::new(outline.width + 1.0, sel) } else { st };
        paint_shape(&p, b.place(rect), g, st, false);
    }
    sides::paint_smart(&p, b.place(rect), &b.draft.shape, sheet);

    // Connection points: ring and key, then their labels in ink where the page writes them.
    let cp = c32(sheet.connection_point);
    for (i, pt) in b.draft.shape.points.iter().enumerate() {
        let c = b.to_screen(rect, pt.at);
        let chosen = b.draft.is_selected(Picked::Point(i));
        p.circle_stroke(c, RING_PX / 2.0, Stroke::new(if chosen { 2.5 } else { 1.5 }, if chosen { sel } else { cp }));
        p.text(c + vec2(-RING_PX, 0.0), Align2::RIGHT_CENTER, &pt.key, ecad_widgets::style::ui_font(ecad_widgets::tokens::ui_type::CAPTION.size), cp);
    }
    for l in labels {
        let x = match l.h {
            TextHAlign::Left => egui::Align::Min,
            TextHAlign::Center => egui::Align::Center,
            TextHAlign::Right => egui::Align::Max,
        };
        let y = match l.v {
            TextVAlign::Top => egui::Align::Min,
            TextVAlign::Middle => egui::Align::Center,
            TextVAlign::Bottom | TextVAlign::Baseline => egui::Align::Max,
        };
        let cap = l.height as f32 * b.scale;
        let font = ecad_widgets::style::ui_font(crate::title_blocks::canvas::font_size(cap));
        crate::title_blocks::canvas::paint_caps(&p, b.to_screen(rect, l.at), Align2([x, y]), l.text.clone(), font, cap, ink);
    }

    // Text slots: the sample in ink_2, a dashed box, the anchor dot (ecad.slot-anchor).
    for (i, s) in b.draft.shape.slots.iter().enumerate() {
        let chosen = b.draft.is_selected(Picked::Slot(i));
        let h = slot_height(&s.text.word());
        let corners = paint_text(
            &p,
            b.to_screen(rect, s.at),
            &draft::slot_sample(&s.text.word(), &b.draft.prefix, b.draft.is_arrow()),
            (h as f32) * b.scale * 1.25,
            s.rotation.0,
            s.h,
            s.v,
            ink2,
        );
        dashed_poly(&p, &corners, Stroke::new(if chosen { 2.0 } else { 1.0 }, if chosen { sel } else { preview }));
        p.circle_filled(b.to_screen(rect, s.at), 2.0, preview);
    }

    // Offers, dashed.
    for o in &b.draft.shape.offers {
        match o {
            Offer::Point { at } => {
                let c = b.to_screen(rect, *at);
                dashed_ring(&p, c, RING_PX, Stroke::new(ecad_widgets::tokens::line::EMPHASIS_PX, preview));
                p.text(
                    c + vec2(-RING_PX - 3.0, 0.0),
                    Align2::RIGHT_CENTER,
                    "point?",
                    ecad_widgets::style::ui_font(ecad_widgets::tokens::ui_type::CAPTION.size),
                    preview,
                );
            }
            Offer::Slot { at, text, .. } => {
                let (w, h) = text_size(text, 3.0);
                let c = [Pt::new(at.x, at.y - 0.6), Pt::new(at.x + w, at.y - 0.6), Pt::new(at.x + w, at.y + h), Pt::new(at.x, at.y + h)];
                let pts: Vec<Pos2> = c.iter().map(|q| b.to_screen(rect, *q)).collect();
                dashed_poly(&p, &pts, Stroke::new(ecad_widgets::tokens::line::ICON_STROKE_PX, preview));
            }
        }
    }

    // Input.
    let place = b.place(rect);
    let raw = resp.hover_pos().map(|q| place.to_mm(q));
    if b.ask_version.is_none() && !(b.entry.is_some() && resp.clicked()) {
        if resp.clicked() || resp.drag_started() {
            b.at_cursor = None;
        }
        b.board.pointer(ui, &resp, &mut b.draft, &mut b.tool, place, GRID, true);
        b.at_cursor = b.board.take_said().or(b.at_cursor.take());
    }
    if b.ask_version.is_none()
        && resp.clicked()
        && let Some(r) = raw
    {
        // A click ends what is typed in place, and is the next one.
        b.commit_entry();
        let at = b.board.cursor.map_or(r, |(at, _)| at);
        b.click(at);
    }
    let inks = Inks { preview, selected: sel, going: c32(sheet.error) };
    b.board.paint(ui, &p, &mut b.draft, place, inks);
    if let Some((at, _)) = b.board.cursor {
        let mark = b.to_screen(rect, at);
        if b.tool == Tool::Point {
            let ok = b.draft.point_refusal(at, None).is_none();
            p.circle_stroke(mark, RING_PX / 2.0, Stroke::new(ecad_widgets::tokens::line::ICON_STROKE_PX, if ok { cp } else { c32(sheet.error) }));
        }
        if matches!(b.tool, Tool::Text | Tool::Point | Tool::Slot | Tool::Origin) {
            let mark = Rect::from_center_size(mark, egui::Vec2::splat(HANDLE));
            p.rect_stroke(mark, 0.0, Stroke::new(ecad_widgets::tokens::line::HAIRLINE_PX, preview), egui::StrokeKind::Middle);
        }
    }

    // A refusal at the cursor.
    if let Some((why, at)) = &b.at_cursor {
        let q = b.to_screen(rect, *at) + vec2(ecad_widgets::tokens::space::L, -ecad_widgets::tokens::space::L);
        let galley = p.layout_no_wrap(why.clone(), ecad_widgets::style::ui_font(ecad_widgets::tokens::ui_type::SMALL.size), c32(shell.text));
        let r = Rect::from_min_size(q, galley.size()).expand(5.0);
        p.rect_filled(r, 4.0, c32(shell.raised));
        p.rect_stroke(r, 4.0, Stroke::new(ecad_widgets::tokens::line::HAIRLINE_PX, c32(shell.error)), egui::StrokeKind::Inside);
        p.galley(q, galley, c32(shell.text));
    }

    let title = title(b).0;
    // The canvas is named by the card's title: what is being made.
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Canvas, true, &title));
    let card = card(ui, rect, b, &mut acts);
    let tabs = sides::tabs(ui, rect, card, b);
    let head = Rect::from_min_size(pos2(card.left(), card.bottom() + space::XS), vec2(card.width(), 0.0));
    // The grid's words at the top right.
    let words = tr!("library.builder.grid_grid_mm_mm_drawn_at", GRID_MM = GRID_MM.to_string());
    let g = p.layout_no_wrap(words, ecad_widgets::style::ui_font(ecad_widgets::tokens::ui_type::SMALL.size), c32(shell.text_2));
    let pill = Rect::from_min_size(
        pos2(rect.right() - space::L - g.size().x - 2.0 * space::M, rect.top() + space::L),
        vec2(g.size().x + 2.0 * space::M, ecad_widgets::tokens::size::CONTROL),
    );
    if pill.left() > tabs.right() + space::M {
        p.rect_filled(pill, 6.0, c32(shell.panel));
        p.rect_stroke(pill, 6.0, Stroke::new(ecad_widgets::tokens::line::HAIRLINE_PX, c32(shell.line)), egui::StrokeKind::Inside);
        p.galley(pos2(pill.left() + space::M, pill.center().y - g.size().y / 2.0), g, c32(shell.text_2));
    }
    if b.tool == Tool::Slot {
        let chips = Rect::from_min_size(head.left_bottom() + vec2(0.0, space::XS), vec2(head.width(), ecad_widgets::tokens::size::CONTROL));
        ui.scope_builder(egui::UiBuilder::new().max_rect(chips), |ui| {
            ui.horizontal(|ui| {
                let used: Vec<String> = b.draft.used_slot_texts().into_iter().map(str::to_string).collect();
                for &(t, label, _) in b.draft.slot_choices() {
                    let label = crate::text::label(label);
                    let taken = used.iter().any(|u| u == t);
                    let r = ui.add_enabled_ui(!taken, |ui| ecad_widgets::prim::Chip::new(label).selected(b.slot_text == t).show(ui).response).inner;
                    r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, !taken, b.slot_text == t, label));
                    ecad_widgets::prim::author_id(&r, &format!("library.builder.slot.{t}"));
                    if r.clicked() && !taken {
                        b.slot_text = t.to_string();
                    }
                }
            });
        });
    }
    let empty = b.draft.shape.graphics.is_empty() && b.draft.shape.points.is_empty() && b.draft.shape.slots.is_empty();
    if empty && !b.board.is_busy() {
        let r = p.text(
            rect.center() + vec2(0.0, HINT_CARD.y),
            Align2::CENTER_CENTER,
            crate::text::label(EMPTY_HINT),
            ecad_widgets::style::ui_font(ecad_widgets::tokens::ui_type::LEAD.size),
            c32(shell.text_3),
        );
        ui.interact(r, egui::Id::unique(HINT), egui::Sense::hover())
            .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, crate::text::label(EMPTY_HINT)));
    }

    // Typing in place: a text, or a point's label.
    let entry_at = b.entry.as_ref().map(|(e, _)| match e {
        Entry::Text(at) => *at,
        Entry::Label(i) => b.draft.shape.points.get(*i).map_or(Pt::new(0.0, 0.0), |p| p.at),
    });
    let entry_q = entry_at.map(|at| b.to_screen(rect, at) + vec2(RING_PX, -ENTRY_RISE));
    if let (Some((e, text)), Some(q)) = (&mut b.entry, entry_q) {
        let placeholder = match e {
            Entry::Label(_) => tr!("library.builder.label"),
            Entry::Text(_) => tr!("commands.actions.text"),
        };
        let mut done = None;
        egui::Area::new(egui::Id::unique(ENTRY)).order(egui::Order::Foreground).fixed_pos(q).show(ui.ctx(), |ui| {
            let r = TextEntry::new(text, placeholder).author_id(ENTRY).placeholder(placeholder).width(ENTRY_WIDTH).show(ui);
            if !r.has_focus() && !r.lost_focus() {
                r.request_focus();
            }
            if r.lost_focus() {
                done = Some(!crate::shell::keys::escape_pressed(ui.ctx()));
            }
        });
        match done {
            Some(true) => b.commit_entry(),
            Some(false) => b.entry = None,
            None => {}
        }
    }

    // Offers: Accept / Skip on hover.
    if resp.clicked() {
        b.offer = None;
    }
    if let Some(i) = raw.and_then(|r| b.offer_at(r)).or(b.offer)
        && let Some(o) = b.draft.shape.offers.get(i).cloned()
    {
        let at = match o {
            Offer::Point { at } | Offer::Slot { at, .. } => at,
        };
        b.offer = Some(i);
        let q = b.to_screen(rect, at) + LABEL_OFFSET;
        egui::Area::new(egui::Id::unique(("library.builder.offer", i))).order(egui::Order::Foreground).fixed_pos(q).show(ui.ctx(), |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                ui.horizontal(|ui| {
                    let what = match &o {
                        Offer::Point { .. } => tr!("library.builder.connection_point").to_string(),
                        Offer::Slot { text, .. } => tr!("library.builder.tag_slot_for_text", text = text.to_string()),
                    };
                    ui.label(egui::RichText::new(what).small());
                    let a = ui.add(ecad_widgets::prim::Button::new(tr!("library.builder.accept")).small());
                    ecad_widgets::prim::author_id(&a, &format!("library.builder.offer.{i}.accept"));
                    if a.clicked() {
                        if let Err(e) = b.draft.accept(i) {
                            b.at_cursor = Some((e.to_string(), at));
                        }
                        b.offer = None;
                    }
                    let s = ui.add(ecad_widgets::prim::Button::new(tr!("library.builder.skip")).kind(ecad_widgets::prim::Kind::Quiet).small());
                    ecad_widgets::prim::author_id(&s, &format!("library.builder.offer.{i}.skip"));
                    if s.clicked() {
                        b.draft.delete(Picked::Offer(i));
                        b.offer = None;
                    }
                });
            });
        });
    }

    // The older-version question.
    if let Some(a) = b.ask_version.clone() {
        let card = Rect::from_center_size(rect.center(), EMPTY_CARD);
        ui.scope_builder(egui::UiBuilder::new().max_rect(card), |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                ui.set_width(card.width() - 20.0);
                ui.label(tr!("library.builder.this_copy_shows_v_shown_v", shown = a.shown.to_string(), newest_seq = a.newest_seq.to_string()));
                ui.add_space(space::S);
                ui.horizontal(|ui| {
                    let n = ui.add(ecad_widgets::prim::Button::new(&tr!("library.builder.edit_v_newest_seq", newest_seq = a.newest_seq.to_string())));
                    ecad_widgets::prim::author_id(&n, VERSION_NEWEST);
                    if n.clicked() {
                        acts.push(Act::EditVersion(a.newest));
                    }
                    let s = ui.add(
                        ecad_widgets::prim::Button::new(&tr!("library.builder.edit_v_shown", shown = a.shown.to_string()))
                            .kind(ecad_widgets::prim::Kind::Quiet),
                    );
                    ecad_widgets::prim::author_id(&s, VERSION_SHOWN);
                    if s.clicked() {
                        b.ask_version = None;
                    }
                });
            });
        });
    }

    // What the tool waits for, along the bottom.
    let own = b.own_words();
    b.intent = b.board.ask(ui, rect, place, &mut b.draft, &mut b.tool, own);
    b.at_cursor = b.board.take_said().or(b.at_cursor.take());
    acts
}

/// The builder's tool strip: its buttons, Draw and Modify with their flyouts.
pub fn strip(ui: &mut egui::Ui, rect: Rect, b: &mut Builder) {
    let shell = ecad_widgets::SHELL;
    ui.painter().rect_filled(rect, 0.0, c32(shell.panel));
    ui.painter().vline(rect.right() - 0.5, rect.y_range(), Stroke::new(ecad_widgets::tokens::line::HAIRLINE_PX, c32(shell.line)));
    // 54 × 44 buttons, an 18 px icon over a 10 px label, as Draw's strip.
    let x = rect.center().x - size::TOOL_BUTTON_W / 2.0;
    let mut y = rect.top() + space::S;
    let tools = [Tool::Select, b.draw_tool, b.modify_tool, Tool::Text, Tool::Point, Tool::Slot, Tool::Origin];
    let words = [
        tr!("commands.actions.select"),
        tr!("commands.actions.draw"),
        tr!("shell.ribbon.modify"),
        tr!("commands.actions.text"),
        tr!("library.builder.point"),
        tr!("inspector.layout_tab.slot"),
        tr!("library.builder.origin"),
    ];
    let mut over_flyout = false;
    for (i, (sb, tool)) in STRIP.iter().zip(tools).enumerate() {
        if i == 4 {
            let d = y + space::XS;
            ui.painter().hline(
                (rect.left() + space::M)..=(rect.right() - space::M),
                d.round() + 0.5,
                Stroke::new(ecad_widgets::tokens::line::HAIRLINE_PX, c32(shell.line_strong)),
            );
            y += 2.0 * space::S;
        }
        let r = Rect::from_min_size(pos2(x, y), vec2(size::TOOL_BUTTON_W, size::TOOL_BUTTON));
        y += size::TOOL_BUTTON + space::XS;
        // Draw and Modify stand for the last of their tools, and open the others beside them.
        let group = if tool.is_draw() {
            Some((&Tool::DRAW[..], "draw", tr!("library.builder.draw_d_tools"), tr!("library.builder.draw_d_tool", tool = tool.label().to_string())))
        } else if tool.is_modify() {
            let tip = tr!("library.edit_tools.modify_m_tool", tool = tool.label().to_string());
            Some((&Tool::MODIFY[..], "modify", tr!("library.edit_tools.modify_m_tools"), tip))
        } else {
            None
        };
        let on = b.side == Side::Symbol && group.as_ref().map_or(b.tool == tool, |(all, ..)| all.contains(&b.tool));
        let resp = strip_button(ui, r, tool.icon(), words.get(i).copied().unwrap_or(""), sb.name, on);
        if group.is_some() {
            let c = if on { c32(shell.on_accent) } else { c32(shell.text_3) };
            let (cx, cy) = (r.right() - 3.0, r.bottom() - 3.0);
            ui.painter().add(egui::Shape::convex_polygon(vec![pos2(cx, cy - 4.0), pos2(cx, cy), pos2(cx - 4.0, cy)], c, Stroke::NONE));
        }
        let resp = resp.on_hover_text(group.as_ref().map_or_else(|| sb.tip.to_string(), |(_, _, _, tip)| tip.clone()));
        if resp.clicked() {
            b.set_tool(tool);
            b.flyout = None;
        }
        let Some((all, name, title, _)) = group else { continue };
        if resp.hovered() {
            b.flyout = Some(name);
        }
        if b.flyout == Some(name) {
            let area = egui::Area::new(egui::Id::unique(("library.builder.flyout", name)))
                .order(egui::Order::Foreground)
                .fixed_pos(pos2(r.right(), r.top()))
                .show(ui.ctx(), |ui| {
                    egui::Frame::popup(ui.style()).show(ui, |ui| {
                        ui.set_min_width(160.0);
                        ecad_widgets::prim::read_value(ui, title);
                        for t in all.iter().copied() {
                            let c = ui.add(ecad_widgets::prim::Button::new(t.label()).kind(ecad_widgets::prim::Kind::Quiet).small());
                            ecad_widgets::prim::author_id(&c, &format!("library.builder.{name}.{}", t.label().to_lowercase()));
                            if c.clicked() {
                                b.set_tool(t);
                                b.flyout = None;
                            }
                        }
                    });
                });
            over_flyout =
                ui.ctx().pointer_hover_pos().is_some_and(|p| area.response.rect.expand(space::S).contains(p) || r.expand(space::S).contains(p));
        }
    }
    if !over_flyout {
        b.flyout = None;
    }
    // The foot: Snap, Grid and Ortho, as Draw's. The builder always snaps to its grid, so they
    // show as on and say so.
    let foot = [(tr!("library.builder.snap"), Icon::Snap), (tr!("library.builder.grid"), Icon::Grid), (tr!("library.builder.ortho"), Icon::Ortho)];
    let mut y = rect.bottom() - space::S - foot.len() as f32 * (size::TOOL_BUTTON + space::XS) + space::XS;
    ui.painter().hline(
        (rect.left() + space::M)..=(rect.right() - space::M),
        (y - space::S).round() + 0.5,
        Stroke::new(ecad_widgets::tokens::line::HAIRLINE_PX, c32(shell.line_strong)),
    );
    for (label, icon) in foot {
        let r = Rect::from_min_size(pos2(x, y), vec2(size::TOOL_BUTTON_W, size::TOOL_BUTTON));
        y += size::TOOL_BUTTON + space::XS;
        ui.painter().rect_filled(r, ecad_widgets::style::corner(ecad_widgets::tokens::radius::TOOL), c32(shell.accent_soft));
        let ink = c32(shell.accent_text);
        ecad_widgets::icons::paint(
            ui.painter(),
            Rect::from_center_size(pos2(r.center().x, r.top() + 6.0 + size::TOOL_ICON / 2.0), vec2(size::TOOL_ICON, size::TOOL_ICON)),
            icon,
            ink,
        );
        ui.painter().text(pos2(r.center().x, r.bottom() - 9.0), Align2::CENTER_CENTER, label, ecad_widgets::style::ui_font(size::TOOL_LABEL), ink);
        ui.interact(r, egui::Id::unique(("library.builder.foot", label)), egui::Sense::hover()).on_hover_text(tr!(
            "library.builder.label_the_builder_always_draws_on",
            label = label.to_string(),
            GRID_MM = GRID_MM.to_string()
        ));
    }
}

/// One builder strip button: the icon over its label `text` (its accessible name), lit while its tool is on; `id`
/// is its stable id.
fn strip_button(ui: &mut egui::Ui, r: Rect, icon: Icon, text: &str, id: &str, on: bool) -> egui::Response {
    let s = ecad_widgets::SHELL;
    let resp = ui.interact(r, egui::Id::unique(("library.builder.strip", id)), egui::Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, text));
    ecad_widgets::prim::author_id(&resp, id);
    let fill = if on {
        Some(s.accent)
    } else if resp.hovered() {
        Some(s.hover)
    } else {
        None
    };
    if let Some(f) = fill {
        ui.painter().rect_filled(r, ecad_widgets::style::corner(ecad_widgets::tokens::radius::TOOL), c32(f));
    }
    let ink = if on {
        c32(s.on_accent)
    } else if resp.hovered() {
        c32(s.text)
    } else {
        c32(s.text_2)
    };
    ecad_widgets::icons::paint(
        ui.painter(),
        Rect::from_center_size(pos2(r.center().x, r.top() + 6.0 + size::TOOL_ICON / 2.0), vec2(size::TOOL_ICON, size::TOOL_ICON)),
        icon,
        ink,
    );
    ui.painter().text(pos2(r.center().x, r.bottom() - 9.0), Align2::CENTER_CENTER, text, ecad_widgets::style::ui_font(size::TOOL_LABEL), ink);
    resp
}
