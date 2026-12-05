//! A popover: a small, non-modal panel anchored under the control that opened it (a menu button's
//! popup). The drawing does not dim.
//!
//! # Semantics
//! - Open or closed is kept per popover id in egui's memory ([`is_open`], [`open`], [`close`],
//!   [`toggle`]); the opening control is its anchor.
//! - Drawn under the anchor, right-aligned to it, `width` wide, on the `panel` ground with the
//!   shell shadow and `radius.popover`, above the page.
//! - Focus: the first control the content adds with [`Focus::add`] takes focus when the popover
//!   opens. Tab and Shift+Tab stay among the controls added (they wrap around). Esc, a click
//!   outside, or a second click on the anchor closes it, and focus goes back to the anchor.
//!
//! Excluded: a modal popover (that is [`crate::dialog`]) and nested popovers.

use egui::{Area, Context, Frame, Id, Key, Margin, Order, Rect, Response, Ui, pos2};

use crate::color;
use crate::style::corner;
use crate::tokens::{line, radius, space};

/// What is kept per popover between frames.
#[derive(Clone, Debug, Default)]
struct Kept {
    open: bool,
    /// The popover opened this frame (its first control takes focus).
    fresh: bool,
    /// The controls added last frame, in order.
    ids: Vec<Id>,
    /// The anchor's id (focus goes back to it on close).
    anchor: Option<Id>,
    /// Where the popover was drawn last frame (clicks outside it close it).
    rect: Option<Rect>,
    /// Shift was held with the last Tab.
    back: bool,
}

fn kept(ctx: &Context, id: Id) -> Kept {
    ctx.data(|d| d.get_temp::<Kept>(id)).unwrap_or_default()
}

fn keep(ctx: &Context, id: Id, k: Kept) {
    ctx.data_mut(|d| d.insert_temp(id, k));
}

/// Whether the popover `id` is open.
pub fn is_open(ctx: &Context, id: Id) -> bool {
    kept(ctx, id).open
}

/// Open the popover `id`.
pub fn open(ctx: &Context, id: Id) {
    let mut k = kept(ctx, id);
    if !k.open {
        k.open = true;
        k.fresh = true;
        k.ids.clear();
        k.rect = None;
    }
    keep(ctx, id, k);
}

/// Close the popover `id`; focus goes back to its anchor.
pub fn close(ctx: &Context, id: Id) {
    let mut k = kept(ctx, id);
    if k.open {
        k.open = false;
        if let Some(a) = k.anchor {
            ctx.memory_mut(|m| m.request_focus(a));
        }
    }
    keep(ctx, id, k);
}

/// Open the popover `id` when closed, else close it (the anchor's click).
pub fn toggle(ctx: &Context, id: Id) {
    if is_open(ctx, id) { close(ctx, id) } else { open(ctx, id) }
}

/// The controls of an open popover, in Tab order.
pub struct Focus {
    ids: Vec<Id>,
    fresh: bool,
}

impl Focus {
    /// Add a control: the first takes focus when the popover opens; Tab stays among those added.
    pub fn add(&mut self, r: &Response) {
        if self.fresh && self.ids.is_empty() {
            r.request_focus();
        }
        self.ids.push(r.id);
    }
}

/// A popover anchored to a control.
pub struct Popover {
    id: Id,
    anchor: Rect,
    anchor_id: Id,
    width: f32,
}

impl Popover {
    /// The popover `id`, under `anchor` (the opening control's response).
    pub fn new(id: Id, anchor: &Response) -> Self {
        Popover { id, anchor: anchor.rect, anchor_id: anchor.id, width: 280.0 }
    }

    /// Its width, px (280 unless set).
    pub fn width(mut self, w: f32) -> Self {
        self.width = w;
        self
    }

    /// Draw it when open: `add` draws the content and adds its controls to [`Focus`]. Closes on Esc
    /// or a click outside it and its anchor (focus back to the anchor). Returns the content's
    /// value while open.
    pub fn show<R>(self, ctx: &Context, add: impl FnOnce(&mut Ui, &mut Focus) -> R) -> Option<R> {
        let mut k = kept(ctx, self.id);
        if !k.open {
            return None;
        }
        k.anchor = Some(self.anchor_id);
        // Keep focus inside: when the last Tab left the controls added, wrap around.
        let focused = ctx.memory(|m| m.focused());
        if !k.fresh
            && let Some(f) = focused
            && !k.ids.contains(&f)
            && f != self.anchor_id
        {
            let to = if k.back { k.ids.last() } else { k.ids.first() };
            if let Some(to) = to {
                ctx.memory_mut(|m| m.request_focus(*to));
            }
        }
        let (tab, shift) = ctx.input(|i| (i.key_pressed(Key::Tab), i.modifiers.shift));
        if tab {
            k.back = shift;
        }
        let s = crate::SHELL;
        let at = pos2(self.anchor.right() - self.width, self.anchor.bottom() + space::XS);
        let mut focus = Focus { ids: Vec::new(), fresh: k.fresh };
        let shown = Area::new(self.id).order(Order::Foreground).fixed_pos(at).show(ctx, |ui| {
            Frame::NONE
                .fill(color(s.panel))
                .stroke(egui::Stroke::new(line::HAIRLINE_PX, color(s.line)))
                .corner_radius(corner(radius::POPOVER))
                .shadow(crate::style::shadow())
                .inner_margin(Margin::same(space::L as i8))
                .show(ui, |ui| {
                    ui.set_width(self.width - 2.0 * space::L);
                    add(ui, &mut focus)
                })
                .inner
        });
        k.ids = focus.ids;
        k.fresh = false;
        k.rect = Some(shown.response.rect);
        let esc = ctx.input(|i| i.key_pressed(Key::Escape));
        let outside = ctx.input(|i| {
            i.pointer.any_click() && i.pointer.interact_pos().is_some_and(|p| !shown.response.rect.contains(p) && !self.anchor.contains(p))
        });
        keep(ctx, self.id, k);
        if esc || outside {
            close(ctx, self.id);
        }
        Some(shown.inner)
    }
}
