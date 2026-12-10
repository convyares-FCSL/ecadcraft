//! A polite live region: words a screen reader says once when they change, without moving focus.
//!
//! # Semantics
//! - [`announce`] keeps the newest words (one per window, in egui's memory); [`announce_new`] does so for
//!   a message that stands while it is shown (a refusal under a table), once when it appears or changes;
//!   [`region`] draws the
//!   region where it is placed (an empty spot of no size) with those words as its name and
//!   `live: polite`, so assistive technology says them when they change.
//! - One region shows per frame; whoever draws [`region`] that frame carries it (the Agent panel
//!   while it is open, else the agent icon).
//! - [`last`] reads the newest words (tests).
//!
//! Excluded: assertive announcements and a queue: a newer announcement replaces the one before.

use egui::{Context, Id, Response, Role, Sense, Ui, WidgetInfo};

fn id() -> Id {
    Id::unique("ecad.widgets.live")
}

/// Keep `text` as the newest announcement.
pub fn announce(ctx: &Context, text: &str) {
    ctx.data_mut(|d| d.insert_temp(id(), text.to_string()));
}

/// Announce `text`, a message `source` shows while it stands, once: when it differs from what `source`
/// announced last.
pub fn announce_new(ctx: &Context, source: &str, text: &str) {
    let said = id().with(source);
    if ctx.data(|d| d.get_temp::<String>(said)).as_deref() != Some(text) {
        ctx.data_mut(|d| d.insert_temp(said, text.to_string()));
        announce(ctx, text);
    }
}

/// The newest announcement, if any.
pub fn last(ctx: &Context) -> Option<String> {
    ctx.data(|d| d.get_temp::<String>(id()))
}

/// The live region, here: no size, its name the newest announcement, `live: polite`. `name` is
/// the region's own label (`agent.live`), kept as its description so tests find it.
pub fn region(ui: &mut Ui, name: &str) -> Response {
    let words = last(ui.ctx()).unwrap_or_default();
    let (_, resp) = ui.allocate_exact_size(egui::Vec2::ZERO, Sense::hover());
    resp.widget_info(|| WidgetInfo::labeled(Role::Label, true, &words));
    let name = name.to_string();
    ui.ctx().accesskit_node_builder(resp.id, |node| {
        node.set_live(egui::accesskit::Live::Polite);
        node.set_description(name);
    });
    resp
}
