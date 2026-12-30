//! The radial wheel: about 190 px across, eight
//! slots on a ring (`crate::tokens::wheel`), centred on the cursor, with a chip above naming the object. Every
//! slot shows its name beside it, outside the ring (moved in from a screen edge rather than cut; brighter under the
//! cursor, dim when greyed); a greyed slot's tooltip says why. It knows
//! nothing of commands: the caller gives each slot's label, icon, whether it is greyed (and why),
//! and an optional short list; the widget reports what was chosen.
//!
//! # Semantics
//! - **Press, move, release**: opened on a right press, the release over a slot runs it; released outside, it cancels.
//!   Released in the centre, or less than the centre's radius from the press, the wheel stays open for a click: a wheel
//!   moved in from an edge has a slot, or nothing, under a pointer that never moved.
//! - **Click, click**: with the button up, a click on a slot runs it; a click outside, or Esc,
//!   cancels; a click in the centre does nothing.
//! - A greyed slot never runs and stays in place. Hovered, its tooltip says why; clicked, the
//!   tooltip stays with a button for the next step, if the caller offers one ([`Event::Next`]).
//! - A slot with a list opens it beside the slot ([`MAX_LIST`] rows at once, the rest by scrolling; never a second
//!   wheel); a row reports [`Event::Choose`]. A greyed row stays in place, its tooltip says why, and it reports nothing.
//! - A **quick** slot with a list runs on a click; hovering it opens the list, which stays while the pointer is on
//!   the slot or the list.
//! - A row may have rows of its own ([`Row::more`]), marked with a chevron: resting on it opens them beside the list,
//!   level with the row; one of them reports [`Event::ChooseMore`], and a click on the row itself still reports
//!   [`Event::Choose`].
//! - **Keyboard** in an open list: Tab and the arrows walk its rows, Enter chooses. On a row with rows of its own, Right
//!   goes to the first of them and Left comes back.
//!
//! Each slot carries its label as its accessible name, at the slot's icon, so tests find it.

use std::f32::consts::TAU;

use egui::epaint::{Mesh, Vertex, WHITE_UV};
use egui::{Color32, Context, Id, Order, Pos2, Rect, Sense, Shape, Stroke, WidgetInfo, pos2, vec2};
use {crate::tokens::Icon, crate::tokens::fade, crate::tokens::radius, crate::tokens::space, crate::tokens::ui_type, crate::tokens::wheel};

/// Most rows a slot's list shows at once.
pub const MAX_LIST: usize = 8;

/// One row of a slot's list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub label: String,
    /// Greyed: why it cannot be chosen.
    pub greyed: Option<String>,
    /// Its own rows, opened beside it.
    pub more: Vec<String>,
}

impl<T: Into<String>> From<T> for Row {
    fn from(label: T) -> Self {
        Row { label: label.into(), greyed: None, more: Vec::new() }
    }
}

/// One slot as the caller describes it.
#[derive(Debug, Clone, PartialEq)]
pub struct SlotSpec {
    pub label: String,
    pub icon: Icon,
    /// Greyed: why it cannot run now.
    pub greyed: Option<String>,
    /// The next step offered for a greyed slot (its button's label).
    pub next: Option<String>,
    /// The slot's short list, if it opens one.
    pub list: Option<Vec<Row>>,
    /// A click runs the slot, and hovering it opens the list; else a click opens the list.
    pub quick: bool,
}

impl SlotSpec {
    pub fn new(label: impl Into<String>, icon: Icon) -> Self {
        SlotSpec { label: label.into(), icon, greyed: None, next: None, list: None, quick: false }
    }
}

/// What happened this frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    None,
    /// Run the slot (clockwise index from the top).
    Run(usize),
    /// A row of a slot's list.
    Choose(usize, usize),
    /// One of a row's own rows: the slot, its list's row, and the row of that.
    ChooseMore(usize, usize, usize),
    /// The next step of a greyed slot.
    Next(usize),
    Cancel,
}

/// The wheel's state between frames, kept by the caller while it is open.
#[derive(Debug, Clone, PartialEq)]
pub struct Wheel {
    /// Its centre on screen.
    pub center: Pos2,
    /// Where the right button that opened it went down, while it is still held (press, move, release).
    pub held: Option<Pos2>,
    /// The slot whose list is open.
    pub list: Option<usize>,
    /// The row of that list whose own rows are open, and where it is drawn.
    pub more: Option<(usize, Rect)>,
    /// The greyed slot whose reason is shown.
    pub reason: Option<usize>,
    /// The keyboard goes back from a row's own rows to that row.
    back: bool,
    /// A frame has been shown (input of the opening frame is not read again).
    shown: bool,
}

impl Wheel {
    /// A wheel opened at `center`; `held` is where the right press that opened it was, if one did.
    pub fn new(center: Pos2, held: Option<Pos2>) -> Self {
        Wheel { center, held, list: None, more: None, reason: None, back: false, shown: false }
    }
}

/// The slot under `p` for a wheel centred at `center`: inside the ring and not in a gap.
pub fn slot_at(center: Pos2, p: Pos2) -> Option<usize> {
    let d = p - center;
    let r = d.length();
    if !(wheel::INNER_RADIUS..=wheel::OUTER_RADIUS).contains(&r) {
        return None;
    }
    // Clockwise from the top, in degrees.
    let a = (d.x.atan2(-d.y).to_degrees() + 360.0) % 360.0;
    let step = 360.0 / wheel::SLOTS as f32;
    let i = ((a + step / 2.0) / step).floor() as usize % wheel::SLOTS;
    let off = (a - i as f32 * step + 540.0) % 360.0 - 180.0;
    (off.abs() <= wheel::SLOT_DEGREES / 2.0).then_some(i)
}

/// The middle of slot `i` (its icon's place).
pub fn slot_center(center: Pos2, i: usize) -> Pos2 {
    let a = (i as f32 * 360.0 / wheel::SLOTS as f32).to_radians();
    let r = (wheel::INNER_RADIUS + wheel::OUTER_RADIUS) / 2.0;
    pos2(center.x + r * a.sin(), center.y - r * a.cos())
}

/// The wheel's accessible label.
pub fn label(ctx: &Context, chip: &str) -> String {
    crate::i18n::format(ctx, "Wheel: {chip}", &[("chip", chip.to_string())])
}

/// Draw the wheel over everything and read this frame's input.
pub fn show(ctx: &Context, w: &mut Wheel, chip: &str, slots: &[Option<SlotSpec>; 8]) -> Event {
    let first = !w.shown;
    w.shown = true;
    let (pos, pressed_primary, released_secondary) = ctx.input(|i| {
        (
            i.pointer.hover_pos().or(i.pointer.interact_pos()),
            i.pointer.button_pressed(egui::PointerButton::Primary),
            i.pointer.button_released(egui::PointerButton::Secondary),
        )
    });
    // A pointer at rest opens and closes no row's rows, so the keyboard can walk them.
    let stirred = first || ctx.input(|i| i.pointer.delta() != egui::Vec2::ZERO || i.smooth_scroll_delta != egui::Vec2::ZERO);
    let esc = crate::keys::escape_pressed(ctx);
    let o = wheel::OUTER_RADIUS;
    let bounds = Rect::from_center_size(w.center, vec2(2.0 * o, 2.0 * o)).expand(space::XL * 2.0);
    // A row's own rows lie over everything else, the ring too where the window leaves no other room.
    let more_rect = w.more.and_then(|(j, at)| {
        let sp = slots.get(w.list?)?.as_ref()?;
        let rows = &sp.list.as_ref()?.get(j)?.more;
        (!rows.is_empty()).then(|| more_rect(ctx, rows, at))
    });
    let in_more = |p: Pos2| more_rect.is_some_and(|r| r.contains(p));
    let hovered = pos.filter(|p| !in_more(*p)).and_then(|p| slot_at(w.center, p));
    let mut ev = Event::None;
    // A quick slot's list opens under the pointer, and goes when it moves on to another slot.
    let quick = |i: usize| slots.get(i).and_then(|s| s.as_ref()).is_some_and(|s| s.quick && s.list.is_some() && s.greyed.is_none());
    if let Some(i) = hovered {
        if quick(i) {
            w.list = Some(i);
        } else if w.list.is_some_and(quick) {
            w.list = None;
        }
        if stirred {
            w.more = None;
        }
    }
    let names = name_rects(ctx, w.center, chip, slots);
    let chip_rect = chip_rect(ctx, w.center, chip);
    let list_rect = w.list.and_then(|i| slots.get(i)?.as_ref().map(|sp| list_rect(ctx, w.center, i, sp, &names, chip_rect)));
    // Every slot names itself beside the ring; the tooltip is a greyed slot's, hovered or clicked (which keeps it), and
    // says why.
    let tip_slot = hovered.filter(|i| slots.get(*i).is_some_and(|s| s.as_ref().is_some_and(|s| s.greyed.is_some()))).or(w.reason);
    let tip = tip_slot.and_then(|i| slots.get(i).and_then(|s| s.as_ref()).map(|sp| (i, sp)));
    let reason_rect = tip.map_or(Rect::NOTHING, |(i, sp)| tip_rect(ctx, w.center, i, sp));

    // The area covers the ring, the chip, the reason and the list, so the page under them hears
    // no click.
    let cover = bounds.union(if reason_rect.is_positive() { reason_rect } else { bounds }).union(list_rect.unwrap_or(bounds));
    let cover = names.iter().fold(cover, |c, (_, r)| c.union(*r)).union(more_rect.unwrap_or(cover));
    egui::Area::new(Id::unique(("ecad.wheel", chip))).order(Order::Foreground).fixed_pos(cover.min).interactable(true).show(ctx, |ui| {
        let bg = ui.allocate_rect(cover, Sense::click_and_drag());
        let name = label(ctx, chip);
        bg.widget_info(|| WidgetInfo::labeled(egui::Role::Group, true, &name));
        let painter = ui.painter().clone();
        let s = crate::SHELL;
        // The ring: one dark disc whose slots light in the accent under the cursor.
        let whole = TAU / 2.0;
        painter.add(ring(w.center, -whole, whole, crate::color(s.line)));
        for (i, slot) in slots.iter().enumerate() {
            let on = hovered == Some(i) || w.list == Some(i);
            let (fill, ink) = match slot {
                None => (crate::color(s.panel), crate::color(s.text_3)),
                Some(sp) if sp.greyed.is_some() => (crate::color(s.panel), crate::color(s.text_3).gamma_multiply(fade::QUIET)),
                Some(_) if on => (crate::color(s.accent), crate::color(s.on_accent)),
                Some(_) => (crate::color(s.panel), crate::color(s.text)),
            };
            painter.add(sector(w.center, i, fill));
            let Some(sp) = slot else { continue };
            let c = slot_center(w.center, i);
            let icon = Rect::from_center_size(c, vec2(18.0, 18.0));
            crate::icons::paint(&painter, icon, sp.icon, ink);
            let r = ui.interact(Rect::from_center_size(c, vec2(28.0, 28.0)), Id::unique(("ecad.wheel.slot", i)), Sense::hover());
            let greyed = sp.greyed.clone();
            r.widget_info(|| {
                let mut info = WidgetInfo::labeled(egui::Role::Button, greyed.is_none(), sp.label.clone());
                info.selected = None;
                info
            });
        }
        // The centre keeps the object visible; the chip names it.
        painter.circle_stroke(w.center, wheel::INNER_RADIUS, Stroke::new(1.0, crate::color(s.line_strong)));
        let font = crate::fonts::font(ui.ctx(), ui_type::BODY_EMPHASIS);
        let galley = painter.layout_no_wrap(chip.to_string(), font, crate::color(s.text));
        painter.rect_filled(chip_rect, crate::style::corner(radius::CHIP), crate::color(s.raised));
        painter.rect_stroke(chip_rect, crate::style::corner(radius::CHIP), Stroke::new(1.0, crate::color(s.line_strong)), egui::StrokeKind::Inside);
        painter.galley(chip_rect.center() - galley.size() / 2.0, galley, crate::color(s.text));
        let chip_r = ui.interact(chip_rect, Id::unique("ecad.wheel.chip"), Sense::hover());
        chip_r.widget_info(|| WidgetInfo::labeled(egui::Role::Label, true, chip.to_string()));

        // Each slot's name beside it: brighter under the cursor, dimmer when greyed.
        let small = crate::fonts::font(ui.ctx(), ui_type::SMALL);
        for (i, r) in &names {
            let Some(Some(sp)) = slots.get(*i) else { continue };
            let ink = if sp.greyed.is_some() {
                crate::color(s.text_3)
            } else if hovered == Some(*i) || w.list == Some(*i) {
                crate::color(s.text)
            } else {
                crate::color(s.text_2)
            };
            painter.rect_filled(*r, crate::style::corner(radius::CHIP), crate::color(s.raised));
            painter.text(r.center(), egui::Align2::CENTER_CENTER, &sp.label, small.clone(), ink);
        }

        // A greyed slot's tooltip: its name, why, and its next step.
        if let Some((i, sp)) = tip {
            painter.rect(
                reason_rect,
                crate::style::corner(radius::TILE),
                crate::color(s.panel),
                Stroke::new(1.0, crate::color(s.line_strong)),
                egui::StrokeKind::Inside,
            );
            let inner = reason_rect.shrink2(vec2(space::M, space::S));
            let title = crate::fonts::font(ui.ctx(), ui_type::BODY_EMPHASIS);
            let small = crate::fonts::font(ui.ctx(), ui_type::SMALL);
            painter.text(pos2(inner.left(), inner.top() + 9.0), egui::Align2::LEFT_CENTER, &sp.label, title, crate::color(s.text));
            if let Some(why) = &sp.greyed {
                let g = painter.layout(why.clone(), small, crate::color(s.text_2), inner.width());
                let h = g.size().y;
                let why_rect = Rect::from_min_size(pos2(inner.left(), inner.top() + 20.0), g.size());
                painter.galley(why_rect.min, g, crate::color(s.text_2));
                // The reason is read by screen readers and tests as a label.
                let wr = ui.interact(why_rect, Id::unique(("ecad.wheel.why", i)), Sense::hover());
                wr.widget_info(|| WidgetInfo::labeled(egui::Role::Label, true, why.clone()));
                if let Some(next) = &sp.next {
                    let r = Rect::from_min_size(pos2(inner.left(), inner.top() + 24.0 + h), vec2(inner.width(), 26.0));
                    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(r).layout(egui::Layout::left_to_right(egui::Align::Center)));
                    if child.add(crate::prim::Button::new(next).small()).clicked() {
                        ev = Event::Next(i);
                    }
                }
            }
        }
        let mut into_more = false;
        let back_to = std::mem::take(&mut w.back).then_some(w.more).flatten().map(|(j, _)| j);
        // A slot's short list.
        if let (Some(i), Some(lr)) = (w.list, list_rect)
            && let Some(Some(sp)) = slots.get(i)
            && let Some(items) = &sp.list
        {
            painter.rect_filled(lr, crate::style::corner(radius::TILE), crate::color(s.raised));
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(lr.shrink(space::XS)).layout(egui::Layout::top_down(egui::Align::Min)));
            child.spacing_mut().item_spacing.y = ROW_H - crate::tokens::size::CONTROL_SMALL;
            egui::ScrollArea::vertical().id_salt(("ecad.wheel.list", i)).auto_shrink([false, false]).show(&mut child, |ui| {
                for (j, item) in items.iter().enumerate() {
                    let b = crate::prim::Button::new(&item.label).kind(crate::prim::Kind::Quiet).small();
                    let b = match &item.greyed {
                        Some(why) => b.disabled(why),
                        None => b,
                    };
                    let r = ui.add(b);
                    let whole = Rect::from_x_y_ranges(lr.x_range(), r.rect.y_range());
                    let over = stirred && pos.is_some_and(|p| !in_more(p) && whole.intersect(ui.clip_rect()).contains(p));
                    if (over || r.gained_focus()) && item.greyed.is_none() {
                        w.more = Some((j, whole));
                    }
                    if opens(item) {
                        let open = w.more.is_some_and(|(m, _)| m == j);
                        let side = Rect::from_center_size(pos2(lr.right() - space::M, whole.center().y), egui::Vec2::splat(space::M));
                        crate::icons::paint(ui.painter(), side, Icon::ChevronRight, crate::color(if open { s.text } else { s.text_3 }));
                        ui.ctx().accesskit_node_builder(r.id, |n| n.set_expanded(open));
                        into_more |= open && step(ui, &r, egui::Key::ArrowRight);
                    }
                    if back_to == Some(j) {
                        r.request_focus();
                    }
                    if r.clicked() {
                        ev = Event::Choose(i, j);
                    }
                }
            });
        }
        // The open row's own rows.
        if let (Some(i), Some((j, _)), Some(mr)) = (w.list, w.more, more_rect)
            && let Some(item) = slots.get(i).and_then(|s| s.as_ref()).and_then(|s| s.list.as_ref()).and_then(|l| l.get(j))
        {
            let edge = Stroke::new(1.0, crate::color(s.line_strong));
            painter.rect(mr, crate::style::corner(radius::TILE), crate::color(s.raised), edge, egui::StrokeKind::Inside);
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(mr.shrink(space::XS)).layout(egui::Layout::top_down(egui::Align::Min)));
            child.spacing_mut().item_spacing.y = ROW_H - crate::tokens::size::CONTROL_SMALL;
            egui::ScrollArea::vertical().id_salt(("ecad.wheel.more", i, j)).auto_shrink([false, false]).show(&mut child, |ui| {
                for (n, label) in item.more.iter().enumerate() {
                    let r = ui.add(crate::prim::Button::new(label).kind(crate::prim::Kind::Quiet).small());
                    if n == 0 && into_more {
                        r.request_focus();
                    }
                    if step(ui, &r, egui::Key::ArrowLeft) {
                        w.back = true;
                        ui.ctx().request_repaint();
                    }
                    if r.clicked() {
                        ev = Event::ChooseMore(i, j, n);
                    }
                }
            });
        }
    });
    if ev != Event::None {
        return ev;
    }
    if esc {
        // Taken, so the command line does not cancel the running command as well.
        crate::keys::take_escape(ctx);
        return Event::Cancel;
    }
    let in_extra = |p: Pos2| in_more(p) || list_rect.is_some_and(|r| r.contains(p)) || (w.reason.is_some() && reason_rect.contains(p));
    let activate = |w: &mut Wheel, i: usize| -> Event {
        match slots.get(i).and_then(|s| s.as_ref()) {
            None => Event::None,
            Some(sp) if sp.greyed.is_some() => {
                w.reason = Some(i);
                Event::None
            }
            Some(sp) if sp.list.is_some() && !sp.quick => {
                w.list = Some(i);
                Event::None
            }
            Some(_) => Event::Run(i),
        }
    };
    if let Some(from) = w.held {
        if released_secondary {
            w.held = None;
            let Some(p) = pos else { return Event::Cancel };
            // Released over an open list: it stays, for a click on a row.
            if in_extra(p) {
                return Event::None;
            }
            if (p - w.center).length().min((p - from).length()) < wheel::INNER_RADIUS {
                return Event::None;
            }
            return match hovered {
                Some(i) => activate(w, i),
                None => Event::Cancel,
            };
        }
        return Event::None;
    }
    if first {
        return Event::None;
    }
    if pressed_primary && let Some(p) = pos {
        if in_extra(p) {
            return Event::None;
        }
        if (p - w.center).length() < wheel::INNER_RADIUS {
            return Event::None;
        }
        return match hovered {
            Some(i) => activate(w, i),
            None => Event::Cancel,
        };
    }
    Event::None
}

/// Most width of a slot's tooltip.
const TIP_W: f32 = 260.0;

/// Where slot `i`'s tooltip goes: beside the ring on the slot's side, level with the slot. A
/// greyed slot's tooltip is taller: it says why and may offer the next step.
fn tip_rect(ctx: &Context, center: Pos2, i: usize, sp: &SlotSpec) -> Rect {
    let c = slot_center(center, i);
    let title = crate::fonts::font(ctx, ui_type::BODY_EMPHASIS);
    let small = crate::fonts::font(ctx, ui_type::SMALL);
    let label_w = ctx.fonts_mut(|f| f.layout_no_wrap(sp.label.clone(), title, Color32::PLACEHOLDER).size().x);
    let (w, h) = match &sp.greyed {
        None => ((label_w + 2.0 * space::M).min(TIP_W), 30.0),
        Some(why) => {
            let text_h = ctx.fonts_mut(|f| f.layout(why.clone(), small, Color32::PLACEHOLDER, TIP_W - 2.0 * space::M).size().y);
            (TIP_W, 2.0 * space::S + 22.0 + text_h + if sp.next.is_some() { 32.0 } else { 0.0 })
        }
    };
    let right = c.x >= center.x - 1.0;
    let x = if right { center.x + wheel::OUTER_RADIUS + space::S } else { center.x - wheel::OUTER_RADIUS - space::S - w };
    Rect::from_min_size(pos2(x, c.y - 15.0), vec2(w, h))
}

/// The room one row of a list takes, and a list's narrowest width.
const ROW_H: f32 = 26.0;
const LIST_W: f32 = 180.0;
/// The narrowest width of a row's own rows.
const MORE_W: f32 = 120.0;

/// Whether a list's row opens rows of its own.
fn opens(row: &Row) -> bool {
    row.greyed.is_none() && !row.more.is_empty()
}

/// `key` was pressed alone on row `r`, which has the focus; Left and Right move it nowhere else from here.
fn step(ui: &egui::Ui, r: &egui::Response, key: egui::Key) -> bool {
    if !r.has_focus() {
        return false;
    }
    let sideways = egui::EventFilter { horizontal_arrows: true, ..Default::default() };
    ui.memory_mut(|m| m.set_focus_lock_filter(r.id, sideways));
    ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, key))
}

/// Where the chip that names the object goes: above the ring and above the top slot's name, which keeps its place over its
/// slot. The chip is there whether that slot has an action or not, so it stands in one place on every wheel.
fn chip_rect(ctx: &Context, center: Pos2, chip: &str) -> Rect {
    let font = crate::fonts::font(ctx, ui_type::BODY_EMPHASIS);
    let size = ctx.fonts_mut(|f| f.layout_no_wrap(chip.to_string(), font, Color32::PLACEHOLDER).size()) + vec2(2.0 * space::M, space::S);
    let bottom = center.y - wheel::OUTER_RADIUS - space::XS - name_size(ctx, "X").y - space::XS;
    Rect::from_min_size(pos2(center.x - size.x / 2.0, bottom - size.y), size)
}

/// How large a slot's name `label` is, with the ground it stands on.
fn name_size(ctx: &Context, label: &str) -> egui::Vec2 {
    let small = crate::fonts::font(ctx, ui_type::SMALL);
    ctx.fonts_mut(|f| f.layout_no_wrap(label.to_string(), small, Color32::PLACEHOLDER).size()) + vec2(2.0 * space::S, space::XS)
}

/// Where the wheel's words are: the chip, each slot's name, then the open list.
pub fn label_rects(ctx: &Context, w: &Wheel, chip: &str, slots: &[Option<SlotSpec>; 8]) -> Vec<Rect> {
    let names = name_rects(ctx, w.center, chip, slots);
    let at = chip_rect(ctx, w.center, chip);
    let list = w.list.and_then(|i| slots.get(i)?.as_ref().map(|sp| list_rect(ctx, w.center, i, sp, &names, at)));
    std::iter::once(at).chain(names.iter().map(|(_, r)| *r)).chain(list).collect()
}

/// Where slot `i`'s list goes: beside the slot, away from the centre, wide enough for its longest row, inside the window
/// and off the slots' `names` and the `chip`. The top slot's list is above its name, and a quick slot's grows away from
/// the slots next to it, so the way to a row crosses none of them.
fn list_rect(ctx: &Context, center: Pos2, i: usize, sp: &SlotSpec, names: &[(usize, Rect)], chip: Rect) -> Rect {
    let list = list_beside(ctx, center, i, sp, names, chip);
    let screen = ctx.content_rect().shrink(space::S);
    let words = || names.iter().map(|(_, r)| *r).chain([chip]);
    let (right, up) = (list.center().x >= center.x, list.center().y < center.y);
    // Off each name in turn, outwards; where the window ends, up or down away from the centre,
    // and shorter if need be.
    let mut at = list;
    for _ in 0..=2 * names.len() {
        let Some(on) = words().find(|r| r.intersects(at)) else { return at };
        let out = if right { on.right() + space::S - at.left() } else { on.left() - space::S - at.right() };
        let aside = at.translate(vec2(out, 0.0));
        let away = if up { on.top() - space::S - at.bottom() } else { on.bottom() + space::S - at.top() };
        at = if screen.contains_rect(aside) { aside } else { at.translate(vec2(0.0, away)).intersect(screen) };
        if at.height() < ROW_H + space::S {
            break;
        }
    }
    list
}

/// [`list_rect`] before it is moved off the names of the other slots.
fn list_beside(ctx: &Context, center: Pos2, i: usize, sp: &SlotSpec, names: &[(usize, Rect)], chip: Rect) -> Rect {
    let name = names.iter().find(|(j, _)| *j == i).map_or(Rect::NOTHING, |(_, r)| *r);
    let rows = sp.list.as_deref().unwrap_or_default();
    let c = slot_center(center, i);
    let screen = ctx.content_rect().shrink(space::S);
    let font = crate::fonts::font(ctx, ui_type::BODY_EMPHASIS);
    let text = |r: &Row| ctx.fonts_mut(|f| f.layout_no_wrap(r.label.clone(), font.clone(), Color32::PLACEHOLDER).size().x);
    let mark = if rows.iter().any(opens) { space::L } else { 0.0 };
    let w = rows.iter().map(text).fold(0.0, f32::max) + 2.0 * (space::L + space::XS) + mark;
    let w = w.max(LIST_W).min(screen.width());
    let mut h = (rows.len().min(MAX_LIST) as f32) * ROW_H + space::S;
    let x = if c.x >= center.x { center.x + wheel::OUTER_RADIUS + space::S } else { center.x - wheel::OUTER_RADIUS - space::S - w };
    if i == 0 {
        let bottom = name.top().min(chip.top()) - space::XS;
        let above = Rect::from_min_size(pos2(name.left().min(screen.right() - w).max(screen.left()), bottom - h), vec2(w, h));
        if above.top() >= screen.top() {
            return above;
        }
    }
    if !sp.quick {
        return Rect::from_min_size(pos2(x, c.y - h / 2.0), vec2(w, h));
    }
    let up = c.y < center.y - 1.0;
    let level = (c.y - center.y).abs() <= 1.0;
    let x = if c.x >= center.x { x.max(name.right() + space::S) } else { x.min(name.left() - space::S - w) };
    // Beside the slot; where the window ends too soon for that, clear of the ring above or below it.
    let inside = x.clamp(screen.left(), (screen.right() - w).max(screen.left()));
    let away = if (inside - x).abs() < 1.0 { c.y - center.y } else { wheel::OUTER_RADIUS + space::S + ROW_H / 2.0 };
    let near = if up { center.y - away.abs() + ROW_H / 2.0 } else { center.y + away.abs() - ROW_H / 2.0 };
    let y = if level {
        c.y - h / 2.0
    } else if up {
        h = h.min((near - screen.top()).max(ROW_H + space::S));
        near - h
    } else {
        h = h.min((screen.bottom() - near).max(ROW_H + space::S));
        near
    };
    Rect::from_min_size(pos2(inside, y), vec2(w, h))
}

/// Where a list row's own `rows` go: beside the list, their first level with the row drawn at `at`, on its other side
/// where the window ends too soon, and inside the window.
fn more_rect(ctx: &Context, rows: &[String], at: Rect) -> Rect {
    let screen = ctx.content_rect().shrink(space::S);
    let font = crate::fonts::font(ctx, ui_type::BODY_EMPHASIS);
    let text = |r: &String| ctx.fonts_mut(|f| f.layout_no_wrap(r.clone(), font.clone(), Color32::PLACEHOLDER).size().x);
    let w = (rows.iter().map(text).fold(0.0, f32::max) + 2.0 * (space::L + space::XS)).max(MORE_W);
    let h = (rows.len().min(MAX_LIST) as f32) * ROW_H + space::S;
    let x = if at.right() + w <= screen.right() { at.right() } else { (at.left() - w).max(screen.left()) };
    let y = (at.top() - space::XS).min(screen.bottom() - h).max(screen.top());
    Rect::from_min_size(pos2(x, y), vec2(w, h))
}

/// Slot `i`'s start and end angle, radians clockwise from the top.
fn span(i: usize) -> (f32, f32) {
    let mid = i as f32 * TAU / wheel::SLOTS as f32;
    let half = (wheel::SLOT_DEGREES / 2.0).to_radians();
    (mid - half, mid + half)
}

/// Slot `i` filled (a ring sector as a triangle strip).
fn sector(center: Pos2, i: usize, fill: Color32) -> Shape {
    let (a0, a1) = span(i);
    ring(center, a0, a1, fill)
}

/// The ring between the inner and outer radius from angle `a0` to `a1` (radians clockwise from
/// the top), filled as a triangle strip.
fn ring(center: Pos2, a0: f32, a1: f32, fill: Color32) -> Shape {
    let steps = (((a1 - a0).abs() / TAU * 96.0).ceil() as u32).max(4);
    let at = |r: f32, a: f32| pos2(center.x + r * a.sin(), center.y - r * a.cos());
    let mut mesh = Mesh::default();
    for k in 0..=steps {
        let a = a0 + (a1 - a0) * k as f32 / steps as f32;
        mesh.vertices.push(Vertex { pos: at(wheel::OUTER_RADIUS, a), uv: WHITE_UV, color: fill });
        mesh.vertices.push(Vertex { pos: at(wheel::INNER_RADIUS, a), uv: WHITE_UV, color: fill });
    }
    for k in 0..steps {
        let b = 2 * k;
        mesh.add_triangle(b, b + 1, b + 2);
        mesh.add_triangle(b + 1, b + 3, b + 2);
    }
    Shape::mesh(mesh)
}

/// Where each slot's name goes: outside the ring beside its slot, away from the centre (to its right on the right
/// half, to its left on the left half, over the top slot and under the bottom one). Kept on screen.
fn name_rects(ctx: &Context, center: Pos2, chip: &str, slots: &[Option<SlotSpec>; 8]) -> Vec<(usize, Rect)> {
    let chip = chip_rect(ctx, center, chip);
    let screen = ctx.content_rect();
    let mut out = Vec::new();
    for (i, slot) in slots.iter().enumerate() {
        let Some(sp) = slot else { continue };
        let size = name_size(ctx, &sp.label);
        let a = (i as f32 * 360.0 / wheel::SLOTS as f32).to_radians();
        let dir = vec2(a.sin(), -a.cos());
        let at = center + dir * (wheel::OUTER_RADIUS + space::XS);
        let x = if dir.x > 0.3 {
            at.x
        } else if dir.x < -0.3 {
            at.x - size.x
        } else {
            at.x - size.x / 2.0
        };
        let y = if dir.y < -0.3 {
            at.y - size.y
        } else if dir.y > 0.3 {
            at.y
        } else {
            at.y - size.y / 2.0
        };
        let r = Rect::from_min_size(pos2(x, y), size);
        // On screen: moved in from an edge rather than cut.
        let dx = (screen.left() - r.left()).max(0.0) + (screen.right() - r.right()).min(0.0);
        let dy = (screen.top() - r.top()).max(0.0) + (screen.bottom() - r.bottom()).min(0.0);
        let mut r = r.translate(vec2(dx, dy));
        // Moved in, it can meet the name across the wheel: it goes past it, away from the centre.
        for _ in 0..wheel::SLOTS {
            let Some(on) = out.iter().map(|(_, r)| *r).chain([chip]).find(|x: &Rect| x.intersects(r)) else { break };
            r = r.translate(vec2(0.0, if dir.y < 0.0 { on.top() - space::XS - r.bottom() } else { on.bottom() + space::XS - r.top() }));
        }
        out.push((i, r));
    }
    out
}
#[cfg(test)]
mod tests {
    use super::*;

    /// A slot's tooltip clears the ring, so it never covers another slot's icon (the
    /// top slot's used to sit on the top-right one).
    #[test]
    fn no_tooltip_covers_a_slot_icon() {
        let ctx = Context::default();
        let mut out = ctx.run_ui(egui::RawInput::default(), |_| {});
        out.textures_delta.clear();
        let c = pos2(500.0, 400.0);
        for i in 0..wheel::SLOTS {
            for greyed in [None, Some("A reason that takes a couple of lines to say, with a way forward.".to_string())] {
                let mut sp = SlotSpec::new("Edit tag", Icon::Edit);
                sp.greyed = greyed;
                let tip = tip_rect(&ctx, c, i, &sp);
                for j in 0..wheel::SLOTS {
                    let icon = Rect::from_center_size(slot_center(c, j), vec2(24.0, 24.0));
                    assert!(!tip.intersects(icon), "slot {i}'s tooltip covers slot {j}'s icon");
                }
            }
        }
    }

    /// The top slot's name stands over its slot as the bottom one's stands under it, and the object's name is above it: a long
    /// name of the object moves no slot's name aside.
    #[test]
    fn the_top_name_is_over_its_slot_and_the_chip_above_it() {
        let ctx = Context::default();
        let mut out = ctx.run_ui(egui::RawInput::default(), |_| {});
        out.textures_delta.clear();
        let c = pos2(500.0, 400.0);
        let slots: [Option<SlotSpec>; 8] = std::array::from_fn(|_| Some(SlotSpec::new("Edit size", Icon::Edit)));
        for chip in ["X1", "Connector pin pair on the hopper supply"] {
            let names = name_rects(&ctx, c, chip, &slots);
            let (top, bottom, chip) = (names[0].1, names[4].1, chip_rect(&ctx, c, chip));
            assert!((top.center().x - c.x).abs() < 0.5 && (bottom.center().x - c.x).abs() < 0.5, "{top:?} {bottom:?}");
            assert!(((c.y - top.bottom()) - (bottom.top() - c.y)).abs() < 0.5, "as far above the ring as the other is below it");
            assert!(chip.bottom() < top.top() && (chip.center().x - c.x).abs() < 0.5, "{chip:?} over {top:?}");
        }
    }

    /// A quick slot's list stays inside the window and off every slot, wherever the wheel opens and however many rows
    /// it has: the click that runs the slot never lands on a row.
    #[test]
    fn a_quick_list_covers_no_slot_and_stays_in_the_window() {
        let ctx = Context::default();
        let window = Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 720.0));
        let mut out = ctx.run_ui(egui::RawInput { screen_rect: Some(window), ..Default::default() }, |_| {});
        out.textures_delta.clear();
        for rows in [1, 40] {
            let mut sp = SlotSpec::new("Add to cable", Icon::Cable);
            sp.quick = true;
            sp.list = Some(vec![Row::from("-W05  H07RN-F 5G1.5 \u{b7} 3 spare"); rows]);
            let mut slots: [Option<SlotSpec>; 8] = Default::default();
            slots[1] = Some(sp.clone());
            for c in [pos2(640.0, 360.0), pos2(1160.0, 200.0), pos2(1160.0, 600.0), pos2(120.0, 200.0)] {
                let list = list_rect(&ctx, c, 1, &sp, &name_rects(&ctx, c, "wire 1", &slots), chip_rect(&ctx, c, "wire 1"));
                assert!(window.contains_rect(list), "{rows} rows at {c:?}: {list:?}");
                for j in 0..wheel::SLOTS {
                    let icon = Rect::from_center_size(slot_center(c, j), vec2(24.0, 24.0));
                    assert!(!list.intersects(icon), "{rows} rows at {c:?}: the list covers slot {j}");
                }
            }
        }
    }
}
