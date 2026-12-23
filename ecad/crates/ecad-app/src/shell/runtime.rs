//! The craft-ui runtime under ECAD's window: installed once on the window's context, then asked for Escape.
//!
//! The runtime keeps Escape, Tab and the clipboard events out of egui's input unless an egui widget has the keyboard,
//! so ECAD's own keys read Escape here. The other per-frame hooks are craft-ui's own (`craft_ui::shell::embed`):
//! `before_ui` in the desktop program, and `logic`, the window's closing, in [`crate::shell::app`].
//!
//! Follows CADCraft's `framework` module. CADCraft's drawing view runs on the same runtime.
//!
//! Excluded: who draws the window's frame (the desktop program decides it before the window opens).

use std::sync::Arc;

use craft_host::target::{Backend, ShellInfo};
use craft_ui::InstallError;
use craft_ui::fonts::{I18nScripts, SystemFonts, UiFonts};
use craft_ui::runtime::keys::{Intent, with_window_intents};
use craft_ui::shell::embed;
use craft_window::policy::Decision;
use craft_window::system::{NoWindows, SystemWindows, WindowSystem};
use eframe::egui;

/// Install the runtime on the desktop window's context, once, before the first pass. `app_id` groups the windows it
/// opens with the main one; `frame` is the decided window frame, `None` when the system decides alone.
///
/// # Errors
/// The context already has the runtime.
pub fn install(ctx: &egui::Context, app_id: &str, frame: Option<Decision>) -> Result<(), InstallError> {
    install_on(ctx, ShellInfo::default().backend(Backend::from_env()), Arc::new(SystemWindows), app_id, frame)
}

/// Install the runtime on a context with no native window: a test's.
pub fn install_headless(ctx: &egui::Context) {
    // It fails only when a test installs it twice; the first install stays.
    let _ = install_on(ctx, ShellInfo::default(), Arc::new(NoWindows), "", None);
}

fn install_on(
    ctx: &egui::Context, shell: ShellInfo, windows: Arc<dyn WindowSystem>, app_id: &str, frame: Option<Decision>,
) -> Result<(), InstallError> {
    let mut spec = craft_ui::InstallSpec::new(shell, windows).app_id(app_id);
    if let Some(frame) = frame {
        spec = spec.frame(frame);
    }
    // egui's own faces for now: ECAD's fonts replace them in the first pass, before anything is drawn.
    let fonts = UiFonts::new(&I18nScripts).system_fonts(SystemFonts::Off);
    embed::install(ctx, spec, &fonts).map(drop)
}

/// Whether Escape was pressed in this pass: egui's key while a widget has the keyboard, otherwise the window's cancel.
/// Leaves it for later readers.
pub fn escape_pressed(ctx: &egui::Context) -> bool {
    let mut cancel = false;
    with_window_intents(ctx, false, |intents| {
        cancel = intents.untaken(&Intent::Cancel);
        false
    });
    cancel || ctx.input(|i| i.key_pressed(egui::Key::Escape))
}

/// Take Escape, the key and the window's cancel, so no later reader acts on it again. Whether there was one.
pub fn take_escape(ctx: &egui::Context) -> bool {
    let key = ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
    let cancel = with_window_intents(ctx, false, |intents| intents.take(Intent::Cancel));
    key || cancel
}
