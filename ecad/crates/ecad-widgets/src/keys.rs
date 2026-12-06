//! Escape as the app sees it. A host may keep a bare Escape out of egui's input while no widget has the
//! keyboard (and hand it to its window instead); the app then installs its own reader in the egui context
//! ([`install`]), and the dialog and the wheel ask through it. With none installed (tests of this crate,
//! the gallery) egui's own key is read.
//!
//! The reader lives in the context, not in the process, so two contexts (two test harnesses) never share one.

/// Whether Escape was pressed in this pass, leaving it for later readers.
pub type Pressed = fn(&egui::Context) -> bool;

/// Takes Escape, so no later reader acts on it again; whether there was one.
pub type Take = fn(&egui::Context) -> bool;

#[derive(Clone, Copy)]
struct Reader {
    pressed: Pressed,
    take: Take,
}

fn id() -> egui::Id {
    egui::Id::unique("ecad_widgets::keys")
}

fn reader(ctx: &egui::Context) -> Option<Reader> {
    ctx.data(|d| d.get_temp::<Reader>(id()))
}

/// Install `pressed` and `take` as this context's Escape reader. The app does it once, before the first frame.
pub fn install(ctx: &egui::Context, pressed: Pressed, take: Take) {
    ctx.data_mut(|d| d.insert_temp(id(), Reader { pressed, take }));
}

/// Whether Escape was pressed in this pass; it stays for later readers.
pub fn escape_pressed(ctx: &egui::Context) -> bool {
    match reader(ctx) {
        Some(r) => (r.pressed)(ctx),
        None => ctx.input(|i| i.key_pressed(egui::Key::Escape)),
    }
}

/// Takes this pass's Escape so nothing after acts on it; whether there was one.
pub fn take_escape(ctx: &egui::Context) -> bool {
    match reader(ctx) {
        Some(r) => (r.take)(ctx),
        None => ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)),
    }
}
