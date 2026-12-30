// Adapted from CADCraft, Copyright (c) 2026 ArtCraft Team and the CADCraft contributors, MIT OR Apache-2.0.
//! The page's side of the interface library's window: the keyboard, Escape, the interface scale and the clipboard keys.
//!
//! The library takes Escape, Tab and the clipboard keys for the whole window unless another control has the keyboard.
//! [`host_canvas`] tells it that the page is the window's document, so it leaves the page Enter, the arrows and the
//! editing keys while nothing else has the focus.

use std::sync::{Arc, OnceLock};

use craft_host::{AppInfo, Host};
use craft_keymap::Overrides;
use craft_ui::runtime::commands::{CommandInput, CommandSet as _, EditCommands, FirePhase, FireSource, Fired, NavCommand};
use craft_ui::runtime::env::{RootEnv, Scale};
use craft_ui::runtime::focus::{self, EditSet, KeepKeys, KeyUse};
use craft_ui::runtime::frame::{FrameInput, FrameOutput};
use craft_ui::runtime::keys::{Intent, with_window_intents};
use craft_ui::runtime::overlay::{self, OpenFilter};
use craft_ui::shell::embed;
use egui::ViewportId;

use super::{CadApp, INTERFACE_SCALES};

/// The program, as the library's own dialogs name it.
pub(super) fn host() -> Arc<Host> {
    Arc::new(Host::builder(AppInfo { id: "ecadcraft", name: "ECADCraft", version: env!("CARGO_PKG_VERSION") }).build())
}

/// F6 is the application's, not the library's.
fn command_overrides() -> Arc<Overrides> {
    static OVERRIDES: OnceLock<Arc<Overrides>> = OnceLock::new();
    let make = || {
        let mut overrides = Overrides::new();
        for id in [NavCommand::NextPane.id(), NavCommand::PreviousPane.id()] {
            overrides.insert(id, Vec::new());
        }
        Arc::new(overrides)
    };
    OVERRIDES.get_or_init(make).clone()
}

impl CadApp {
    /// Call once a frame before the first pass, where the window's raw input is read: takes what the library gathered and
    /// gives it the theme and the interface scale.
    pub fn before_input(&mut self, ctx: &egui::Context) {
        embed::before_input(ctx, |output| self.frame_input(ctx, output));
    }

    fn frame_input(&mut self, ctx: &egui::Context, output: FrameOutput) -> FrameInput {
        self.keep_fired_edits(ctx, &output.fired);
        let mode = if self.options.colours.dark { craft_theme::Mode::Dark } else { craft_theme::Mode::Light };
        let root = RootEnv::new().mode(mode).scale(Scale::new(self.options.interface_scale));
        FrameInput::new(root).commands(CommandInput::new().overrides(command_overrides())).host(Arc::clone(&self.framework_host))
    }

    /// Copy, Cut and Paste that the library ran as its own commands because nothing had them: the page takes them.
    fn keep_fired_edits(&mut self, ctx: &egui::Context, fired: &[Fired]) {
        let before = self.fired_edits.len();
        self.fired_paste = fired.iter().find_map(|f| f.pasted.as_ref()?.text.as_deref().map(str::to_string));
        for f in fired.iter().filter(|f| f.source == FireSource::Key && f.phase == FirePhase::Press && !f.mods.shift) {
            let id = f.command.id.as_str();
            let command = [(EditCommands::Copy, "copyclip"), (EditCommands::Cut, "cutclip"), (EditCommands::Paste, "pasteclip")];
            self.fired_edits.extend(command.iter().find(|(c, _)| id == c.id()).map(|(_, command)| *command));
        }
        if self.fired_edits.len() > before {
            ctx.request_repaint_of(ViewportId::ROOT);
        }
    }

    /// Take the text pasted this frame, so the page does not paste too: for a host's own list, while it is shown.
    pub fn take_pasted_text(&mut self, ctx: &egui::Context) -> Option<String> {
        // With an egui widget focused the paste stays among egui's events, else the library has it.
        let event = ctx.input_mut(|i| {
            let at = i.events.iter().position(|e| matches!(e, egui::Event::Paste(_)))?;
            if let egui::Event::Paste(text) = i.events.remove(at) { Some(text) } else { None }
        });
        let fired = self.fired_paste.take();
        if fired.is_some() {
            self.fired_edits.retain(|c| *c != "pasteclip");
        }
        event.or(fired)
    }

    /// Take the Ctrl+C pressed with no widget focused, so the page does not copy too: for a host's own list, while it is shown.
    pub fn take_copy(&mut self) -> bool {
        let before = self.fired_edits.len();
        self.fired_edits.retain(|c| *c != "copyclip");
        self.fired_edits.len() < before
    }

    /// Ctrl and `+` or `-` make the interface larger or smaller, Ctrl+Shift+0 its own size again, also from a text field.
    pub(super) fn zoom_keys(&mut self, ctx: &egui::Context) {
        use egui::gui_zoom::kb_shortcuts::{ZOOM_IN, ZOOM_IN_SECONDARY, ZOOM_OUT};
        // Ctrl+0 is the application's.
        const OWN_SIZE: egui::KeyboardShortcut = egui::KeyboardShortcut::new(egui::Modifiers::COMMAND.plus(egui::Modifiers::SHIFT), egui::Key::Num0);
        let shown = self.options.interface_scale;
        let step = |by: f32| ((shown + by).clamp(*INTERFACE_SCALES.start(), *INTERFACE_SCALES.end()) * 10.0).round() / 10.0;
        let scale = ctx.input_mut(|input| {
            if input.consume_shortcut(&OWN_SIZE) {
                1.0
            } else if input.consume_shortcut(&ZOOM_IN) || input.consume_shortcut(&ZOOM_IN_SECONDARY) {
                step(0.1)
            } else if input.consume_shortcut(&ZOOM_OUT) {
                step(-0.1)
            } else {
                shown
            }
        });
        if scale != shown {
            self.options.interface_scale = scale;
            ctx.request_repaint_of(ViewportId::ROOT);
        }
    }
}

/// The page, for the keyboard focus.
pub(super) fn drawing_id() -> egui::Id {
    egui::Id::unique("ecad-page")
}

/// Tells the library that the page, drawn in this pass, is the window's document. `keeps_tab`: Tab is the page's too;
/// otherwise it goes on to the next control.
pub(super) fn host_canvas(ctx: &egui::Context, keeps_tab: bool) {
    const KEYS: KeyUse = KeyUse::CANVAS.with_edits(EditSet::ALL);
    let keys = if keeps_tab { KEYS.with_keep(KeepKeys::Tab) } else { KEYS };
    focus::host_canvas(ctx, drawing_id(), keys);
}

/// Whether a dialog, a menu or a popup is open.
pub(super) fn overlay_open(ctx: &egui::Context) -> bool {
    egui::Popup::is_any_open(ctx) || overlay::any_open(ctx, OpenFilter::Modal)
}

/// Whether a control other than the page has the keyboard.
pub fn widget_has_keyboard(ctx: &egui::Context) -> bool {
    ctx.egui_wants_keyboard_input() && !ctx.memory(|memory| memory.has_focus(drawing_id()))
}

/// Whether the window's cancel, an Escape while nothing has the library's focus, is there and nobody took it.
pub(super) fn window_cancel_pending(ctx: &egui::Context) -> bool {
    let mut pending = false;
    with_window_intents(ctx, false, |intents| {
        pending = intents.untaken(&Intent::Cancel);
        false
    });
    pending
}
