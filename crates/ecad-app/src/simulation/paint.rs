//! Paints a trial over its page: live lines and the way the current goes, contacts as they stand, what is lit, in or turning, what
//! tripped or broke, and cut wires. Shapes over the page, never part of the drawing, so none of it prints.

use ecad_canvas::geom::Vec2;
use ecad_canvas::view::canvas::Xf;
use ecad_electrical::circuits::simulation::page::{Box2, Channel, Contact, Symbol};
use ecad_electrical::circuits::simulation::run::State;
use ecad_electrical::circuits::simulation::solve::Flow;
use ecad_engine::simulation::Picture;
use ecad_model::Pt;
use ecad_model::palette::{Color, Sheet};
use ecad_widgets::tokens::{fade, hue, line, radius};
use eframe::egui::{self, Color32, Pos2, Rect, Shape, Stroke, StrokeKind, pos2, vec2};

use super::looks::{Body, Drawn, Looks};
use super::scene::{CutMark, Scene, Tone, on};
use super::slider::{Hands, Place, Slider};
use super::words;

/// A live line's width in millimetres, and the least and the most of it on the screen.
const LIVE_MM: f64 = 0.65;
const LIVE_PX: std::ops::RangeInclusive<f32> = 3.0..=6.0;
/// The mark that shows the way: its length in millimetres, its least and most on the screen, and its half width by its length.
const ARROW_MM: f64 = 2.4;
const ARROW_PX: std::ops::RangeInclusive<f32> = 8.0..=15.0;
const ARROW_HALF: f32 = 0.5;
/// From one mark to the next, in lengths of the mark, and how many millimetres they go in a millisecond of the circuit.
const ARROW_EVERY: f32 = 5.5;
const ARROW_SPEED: f64 = 0.014;
/// What covers a drawn blade, as a part of a live line's width more.
const COVER_PX: f32 = 2.0;
/// How much of a symbol nothing is known of shows through.
const VEIL: f32 = 0.62;
/// How strongly a lamp is lit, and what works is filled.
const LIT: f32 = 0.75;
const WORKS: f32 = 0.28;
/// How long what went wrong is strong and then faint, in seconds, and how strongly it is filled.
pub(crate) const FLASH_S: f64 = 0.35;
const FLASH_FILL: f32 = 0.3;
/// Round a symbol that flashes, in millimetres.
const ROUND_MM: f64 = 0.5;
const FLASH_PX: [f32; 2] = [3.0, 1.0];
/// The mark of a cut wire: its radius in millimetres and on the screen at least.
const CUT_MM: f64 = 1.9;
const CUT_LEAST_PX: f32 = 7.0;
/// The dot of a PLC channel.
const DOT_MM: f64 = 1.1;
const DOT_LEAST_PX: f32 = 4.0;
/// The arrow in a motor: how far inside its ring, how far round it goes, and its turns in a millisecond at full speed.
const TURN_INSIDE: f64 = 0.8;
const TURN_ROUND: f64 = 1.7;
const TURN_SPEED: f64 = 0.0055;
const TURN_STEPS: u32 = 14;
/// What covers the dot the page view has where a wire ends, on the screen.
const END_PX: f32 = ecad_model::palette::marker::WIRE_END_ATTACHED_PX / 2.0 + 0.5;
/// Room round a note's words, on the screen.
pub(crate) const NOTE_PAD: egui::Vec2 = egui::vec2(4.0, 1.5);
/// The height of a note's words in millimetres, and the least and the most of it on the screen.
const NOTE_MM: f64 = 2.7;
const NOTE_PX: std::ops::RangeInclusive<f32> = 10.5..=16.0;

/// The moment a page is painted at.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Moment {
    /// The time of the circuit, in milliseconds.
    pub(crate) circuit_ms: u64,
    /// The time of the window, in seconds.
    pub(crate) window_s: f64,
    pub(crate) flow: bool,
}

/// The font of a note at `scale` points to the millimetre.
pub(crate) fn note_font(ctx: &egui::Context, scale: f64) -> egui::FontId {
    let px = ((NOTE_MM * scale) as f32).clamp(*NOTE_PX.start(), *NOTE_PX.end());
    // Half points, so that zooming does not make a font of every size.
    let size = (px * 2.0).round() / 2.0;
    ecad_widgets::fonts::font(ctx, ecad_widgets::tokens::ui_type::TypeStyle { size, ..ecad_widgets::tokens::ui_type::BODY_EMPHASIS })
}

/// The radius of the mark of a cut wire, in millimetres, at `scale` points to the millimetre.
pub(crate) fn cut_mm(scale: f64) -> f64 {
    CUT_MM.max(f64::from(CUT_LEAST_PX) / scale)
}

/// Where a page is painted.
struct On<'a> {
    p: &'a egui::Painter,
    xf: &'a Xf,
    sheet: &'static Sheet,
    live: f32,
}

fn c32(c: Color) -> Color32 {
    ecad_widgets::color(c)
}

fn between(px: f64, range: std::ops::RangeInclusive<f32>) -> f32 {
    (px as f32).clamp(*range.start(), *range.end())
}

/// Paints `picture` as it is at `now`.
pub(crate) fn paint(
    p: &egui::Painter, xf: &Xf, sheet: &'static Sheet, scene: &Scene, (picture, looks): (&Picture, &Looks), (now, hands): (Moment, &Hands),
) {
    let o = On { p, xf, sheet, live: between(LIVE_MM * xf.scale, LIVE_PX) };
    let look = |s: &Symbol| looks.get(&(s.rep, s.part));
    for s in &picture.symbols {
        if s.grey {
            p.rect_filled(o.rect(&s.at, 0.0), 0.0, c32(sheet.sheet).gamma_multiply(VEIL));
        }
        o.body(s, look(s).and_then(|l| l.body.as_ref()), now);
    }
    for l in &scene.live {
        // What goes back has no voltage: only its marks show.
        if l.colour != sheet.ink_2 {
            p.add(Shape::line(l.points.iter().map(|at| o.at(*at)).collect(), Stroke::new(o.live, c32(l.colour))));
        }
    }
    // The green dots where wires end are for drawing: here they have the colour of their line, and are pale on a dead one.
    for (at, colour) in scene.ends() {
        p.circle_filled(o.at(at), END_PX, c32(colour.unwrap_or(sheet.grid)));
    }
    for s in picture.symbols.iter().filter(|s| s.channels.is_empty()) {
        let drawn = look(s).map(|l| l.contacts.as_slice()).unwrap_or_default();
        for (contact, drawn) in s.contacts.iter().zip(drawn) {
            o.contact(contact, drawn, scene);
        }
    }
    if now.flow {
        let mut marks = egui::Mesh::default();
        for l in &scene.live {
            if let Some(flow) = l.flow {
                o.arrows(&mut marks, &l.points, flow, c32(l.colour), now);
            }
        }
        p.add(Shape::mesh(marks));
    }
    let has_slider = |c: &&Channel| scene.sliders.iter().any(|slider| slider.of.place == Place::Dot(c.at));
    for c in picture.symbols.iter().flat_map(own_channels).filter(|c| !has_slider(c)) {
        o.channel(c);
    }
    for cut in &scene.cuts {
        o.cut(cut);
    }
    for s in picture.symbols.iter().filter(|s| s.flashes || s.state == State::Jammed) {
        o.flash(&s.at, now);
    }
    for slider in &scene.sliders {
        o.slider(slider, hands);
    }
    let font = note_font(p.ctx(), xf.scale);
    for note in &scene.notes {
        let (edge, ink, ground) = match note.tone {
            Tone::Figure(colour) => (colour, sheet.ink, sheet.sheet),
            Tone::State => (on(hue::GREEN, sheet), sheet.ink, sheet.sheet),
            Tone::Value(forced) => (if forced { sheet.selection } else { sheet.ink_2 }, sheet.ink, sheet.sheet),
            Tone::Error => (sheet.error, sheet.sheet, sheet.error),
        };
        let galley = p.layout_no_wrap(note.text.clone(), font.clone(), c32(ink));
        let r = Rect::from_center_size(o.at(note.at), galley.size() + 2.0 * NOTE_PAD);
        let width = if note.tone == Tone::Value(true) { line::EMPHASIS_PX } else { line::HAIRLINE_PX };
        p.rect(r, ecad_widgets::style::corner(radius::CHIP / 2.0), c32(ground), Stroke::new(width, c32(edge)), StrokeKind::Inside);
        p.galley(r.min + NOTE_PAD, galley, c32(ink));
    }
}

/// The channels `s` draws a point of their own for. One that shares its point is drawn by its common there, and not itself.
pub(crate) fn own_channels(s: &Symbol) -> impl Iterator<Item = &Channel> {
    s.channels.iter().filter(|c| s.channels.iter().filter(|o| o.at == c.at).count() == 1)
}

/// Outlines what the pointer is on.
pub(crate) fn outline(p: &egui::Painter, xf: &Xf, sheet: &Sheet, at: &Box2) {
    let pad = (ROUND_MM * xf.scale) as f32;
    let r = Rect::from_two_pos(xf.to_screen(Vec2::new(at.lo.x, at.lo.y)), xf.to_screen(Vec2::new(at.hi.x, at.hi.y))).expand(pad);
    let stroke = Stroke::new(line::SELECTED_PX, c32(sheet.selection));
    p.rect(r, ecad_widgets::style::corner(radius::CHIP), c32(sheet.selection).gamma_multiply(fade::TINT / 2.0), stroke, StrokeKind::Middle);
}

impl On<'_> {
    fn at(&self, p: Pt) -> Pos2 {
        self.xf.to_screen(Vec2::new(p.x, p.y))
    }

    fn px(&self, mm: f64) -> f32 {
        (mm * self.xf.scale) as f32
    }

    fn rect(&self, b: &Box2, round_mm: f64) -> Rect {
        Rect::from_two_pos(self.at(b.lo), self.at(b.hi)).expand(self.px(round_mm))
    }

    /// A lamp that is lit, a coil that is in, what works; and the arrow of a motor.
    fn body(&self, s: &Symbol, body: Option<&Body>, now: Moment) {
        let Some(body) = body else { return };
        let green = c32(on(hue::GREEN, self.sheet));
        let fill = match s.state {
            State::Lit => c32(hue::YELLOW.dark).gamma_multiply(LIT),
            State::PulledIn | State::Working | State::Turning { .. } => green.gamma_multiply(WORKS),
            // A supply that gives, and no switch: that has no body.
            State::On if s.contacts.is_empty() && s.channels.is_empty() => green.gamma_multiply(WORKS / 2.0),
            State::On
            | State::Unknown
            | State::Joined
            | State::Off
            | State::Tripped
            | State::Jammed
            | State::Broken
            | State::At { .. }
            | State::WaitsForReset
            | State::WaitsForFeedback
            | State::WaitsForChannel => return,
        };
        match body {
            Body::Round { center, radius } => {
                self.p.circle_filled(self.at(*center), self.px(*radius), fill);
                if let State::Turning { forward, .. } = s.state {
                    self.turning(*center, *radius, forward, green, now);
                }
            }
            Body::Corners(corners) => {
                self.p.add(Shape::convex_polygon(corners.iter().map(|c| self.at(*c)).collect(), fill, Stroke::NONE));
            }
        }
    }

    fn turning(&self, center: Pt, radius: f64, forward: bool, colour: Color32, now: Moment) {
        let way = if forward { -1.0 } else { 1.0 };
        let turned = (now.circuit_ms as f64 * TURN_SPEED) % std::f64::consts::TAU;
        let r = (radius - TURN_INSIDE).max(radius / 2.0);
        // Clockwise is forward, as on a drawing seen from the shaft.
        let on_ring = |a: f64| self.at(Pt::new(center.x + r * a.cos(), center.y + r * a.sin()));
        let angle = |i: u32| way * (turned + TURN_ROUND * f64::from(i) / f64::from(TURN_STEPS));
        let points: Vec<Pos2> = (0..=TURN_STEPS).map(|i| on_ring(angle(i))).collect();
        if let [.., before, last] = points.as_slice() {
            let mut mesh = egui::Mesh::default();
            arrow(&mut mesh, *last + (*last - *before), (*last - *before).normalized(), self.arrow(), colour);
            self.p.add(Shape::mesh(mesh));
        }
        self.p.add(Shape::line(points, Stroke::new(self.live, colour)));
    }

    fn arrow(&self) -> f32 {
        between(ARROW_MM * self.xf.scale, ARROW_PX)
    }

    /// The marks along a line, moving the way the current goes.
    fn arrows(&self, mesh: &mut egui::Mesh, points: &[Pt], flow: Flow, colour: Color32, now: Moment) {
        let size = self.arrow();
        let every = size * ARROW_EVERY;
        let gone = self.px(now.circuit_ms as f64 * ARROW_SPEED % f64::from(every / self.xf.scale as f32));
        let mut path: Vec<Pos2> = points.iter().map(|p| self.at(*p)).collect();
        if flow == Flow::Back {
            path.reverse();
        }
        let clip = self.p.clip_rect().expand(size);
        // How far the next mark is.
        let mut to_go = gone;
        for (a, b) in path.iter().zip(path.iter().skip(1)) {
            let (long, way) = ((*b - *a).length(), (*b - *a).normalized());
            let mut d = to_go;
            while d <= long {
                let tip = *a + way * d;
                // Not over a corner or an end.
                if clip.contains(tip) && d >= size && d + size / 2.0 <= long {
                    arrow(mesh, tip + way * (size / 2.0), way, size, colour);
                }
                d += every;
            }
            to_go = d - long;
        }
    }

    /// A contact as it stands: one that lies otherwise than drawn is covered, and drawn as it stands now. What is not in its default state
    /// has a colour that nothing else has; the rest is in ink, a breaker that is on too. A main pole that is closed is as wide as a live line, so
    /// that it is told from an open one where the whole page is in sight.
    fn contact(&self, c: &Contact, drawn: &Drawn, scene: &Scene) {
        let Some(blade) = drawn.blade else {
            // No blade to move: a dot says whether it is closed, once that is not its default state.
            if c.closed == drawn.by_default {
                return;
            }
            let middle = Pt::new(f64::midpoint(c.ends[0].x, c.ends[1].x), f64::midpoint(c.ends[0].y, c.ends[1].y));
            self.dot(middle, c.closed, self.sheet.ink);
            return;
        };
        let has_moved = c.closed != drawn.closed;
        if has_moved {
            let cover = Stroke::new(self.live + COVER_PX, c32(self.sheet.sheet));
            for [a, b] in &drawn.goes {
                self.p.line_segment([self.at(*a), self.at(*b)], cover);
            }
        }
        // The leads are wire: in the colour of their line, or as the page has them.
        let lead = Stroke::new(self.px(f64::from(ecad_model::palette::line::SYMBOL_MM)).max(line::HAIRLINE_PX), c32(self.sheet.ink));
        for (end, to) in [(c.ends.get(blade.at), blade.pivot), (c.ends.get(1 - blade.at), blade.to)] {
            let Some(end) = end else { continue };
            match scene.live_at(*end) {
                Some(colour) => _ = self.p.line_segment([self.at(*end), self.at(to)], Stroke::new(self.live, c32(colour))),
                None if has_moved => _ = self.p.line_segment([self.at(*end), self.at(to)], lead),
                None => {}
            }
        }
        let is_default = c.closed == drawn.by_default;
        let stroke = match (is_default, c.closed && c.power) {
            (true, false) => lead,
            (true, true) => Stroke::new(self.live, c32(self.sheet.ink)),
            (false, _) => Stroke::new(self.live, c32(on(hue::MOVED, self.sheet))),
        };
        let as_drawn = [[blade.pivot, blade.tip]];
        let seen: &[[Pt; 2]] = match (has_moved, is_default) {
            (true, _) => &drawn.comes,
            (false, false) => &as_drawn,
            (false, true) if c.closed && c.power => &as_drawn,
            (false, true) => &[],
        };
        for [a, b] in seen {
            let ends = [self.at(*a), self.at(*b)];
            self.p.line_segment(ends, stroke);
            for end in ends {
                self.p.circle_filled(end, stroke.width / 2.0, stroke.color);
            }
        }
    }

    fn dot(&self, at: Pt, on_: bool, ink: Color) {
        let r = self.px(DOT_MM).max(DOT_LEAST_PX);
        let fill = if on_ { on(hue::GREEN, self.sheet) } else { self.sheet.sheet };
        self.p.circle(self.at(at), r, c32(fill), Stroke::new(line::SELECTED_PX, c32(ink)));
    }

    fn channel(&self, c: &Channel) {
        self.dot(c.at, c.on, self.sheet.ink);
        if c.beyond.is_some() {
            self.p.circle_filled(self.at(c.at), self.px(DOT_MM).max(DOT_LEAST_PX), c32(self.sheet.error));
        }
        if c.forced {
            let r = self.px(DOT_MM).max(DOT_LEAST_PX) + 2.0 * line::EMPHASIS_PX;
            self.p.circle_stroke(self.at(c.at), r, Stroke::new(line::EMPHASIS_PX, c32(self.sheet.selection)));
        }
    }

    /// A track with its knob, filled as far as the value goes, and the ends of the range beside it while it is pointed at or dragged.
    fn slider(&self, slider: &Slider, hands: &Hands) {
        let (rect, sheet) = (slider.rect(self.xf), self.sheet);
        let is_wrong = slider.of.beyond.is_some();
        let ink = c32(if is_wrong { sheet.error } else { on(hue::GREEN, sheet) });
        let round = ecad_widgets::style::corner(rect.height() / 2.0);
        if hands.picked == Some(slider.of.thing) {
            let ring = Stroke::new(line::FOCUS_RING_PX, c32(sheet.selection));
            self.p.rect_stroke(
                rect.expand(line::FOCUS_RING_PX),
                ecad_widgets::style::corner(rect.height() / 2.0 + line::FOCUS_RING_PX),
                ring,
                StrokeKind::Outside,
            );
        }
        self.p.rect_filled(rect, round, c32(sheet.sheet));
        let knob = slider.knob(rect);
        let r = rect.height() / 2.0;
        if !is_wrong {
            let gone = Rect::from_min_max(rect.min, pos2(knob.x + r, rect.bottom()));
            self.p.rect_filled(gone, round, ink.gamma_multiply(WORKS));
        }
        self.p.rect_stroke(rect, round, Stroke::new(line::SELECTED_PX, ink), StrokeKind::Inside);
        self.p.circle_filled(knob, r, ink);
        if is_wrong {
            let font = ecad_widgets::tokens::ui_type::TypeStyle { size: r * 1.7, ..ecad_widgets::tokens::ui_type::BODY_EMPHASIS };
            self.p.text(knob, egui::Align2::CENTER_CENTER, "!", ecad_widgets::fonts::font(self.p.ctx(), font), c32(sheet.sheet));
        }
        if !hands.has_ends(slider.of.thing) {
            return;
        }
        let font = note_font(self.p.ctx(), self.xf.scale);
        for (value, x, side) in [(slider.of.takes.low, rect.left(), -1.0), (slider.of.takes.high, rect.right(), 1.0)] {
            let galley = self.p.layout_no_wrap(words::number(value), font.clone(), c32(sheet.ink_2));
            let size = galley.size() + vec2(NOTE_PAD.x, 0.0);
            let at = Rect::from_center_size(pos2(x + side * (size.x / 2.0 + NOTE_PAD.x), rect.center().y), size);
            self.p.rect_filled(at, 0.0, c32(sheet.sheet));
            self.p.galley(at.center() - galley.size() / 2.0, galley, c32(sheet.ink_2));
        }
    }

    fn cut(&self, cut: &CutMark) {
        let (at, r) = (self.at(cut.mark), self.px(CUT_MM).max(CUT_LEAST_PX));
        let stroke = Stroke::new(line::EMPHASIS_PX, c32(self.sheet.error));
        // Beside its line, a stroke through the line says where.
        let to = self.at(cut.at);
        if to.distance(at) > r {
            self.p.line_segment([at, to + (to - at).normalized() * r / 2.0], stroke);
        }
        self.p.circle(at, r, c32(self.sheet.sheet), stroke);
        let d = r / 2.0;
        self.p.line_segment([at - vec2(d, d), at + vec2(d, d)], stroke);
        self.p.line_segment([at + vec2(-d, d), at + vec2(d, -d)], stroke);
    }

    fn flash(&self, at: &Box2, now: Moment) {
        let is_strong = is_strong(now.window_s);
        let error = c32(self.sheet.error);
        let [strong, faint] = FLASH_PX;
        let fill = if is_strong { FLASH_FILL } else { fade::TINT / 2.0 };
        let stroke = Stroke::new(if is_strong { strong } else { faint }, error);
        self.p.rect(self.rect(at, ROUND_MM), ecad_widgets::style::corner(radius::CHIP), error.gamma_multiply(fill), stroke, StrokeKind::Middle);
    }
}

/// Whether what flashes is strong at `window_s`.
pub(crate) fn is_strong(window_s: f64) -> bool {
    (window_s / FLASH_S).floor() % 2.0 == 0.0
}

/// A filled arrow head with its tip at `tip`.
fn arrow(mesh: &mut egui::Mesh, tip: Pos2, way: egui::Vec2, size: f32, colour: Color32) {
    let (back, side) = (tip - way * size, way.rot90() * size * ARROW_HALF);
    let first = mesh.vertices.len() as u32;
    for at in [tip, back + side, back - side] {
        mesh.colored_vertex(pos2(at.x, at.y), colour);
    }
    mesh.add_triangle(first, first + 1, first + 2);
}
