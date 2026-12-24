//! The window and the page view: CADCraft's canvas, window frame, theme, icons and translation lookup.
//!
//! Excluded: ECAD's own shell, panels and widgets (`ecad-app`, `ecad-widgets`).

pub use cadcraft_ui_egui::{CadApp, ControlRequest, Embedding, PendingReply, Services, now_ms};

// CADCraft's loopback control server and its reader of the system's animation setting, built from
// their own unchanged sources (`#[path]` is relative to this file's folder, `src`).
#[path = "../../../../apps/cadcraft/src/control_server.rs"]
pub mod control_server;
#[path = "../../../../apps/cadcraft/src/system_animations.rs"]
pub mod system_animations;

/// Page to screen and back.
pub mod canvas {
    pub use cadcraft_ui_egui::canvas::Xf;
}

/// The question asked when a changed drawing closes.
pub mod closing {
    pub use cadcraft_ui_egui::closing::{Choice, Closing};
}

/// The control channel's pictures.
pub mod control {
    pub use cadcraft_ui_egui::control::save_screenshot;
}

/// The runtime CADCraft's interface runs on: installed once, then its hooks each frame.
pub mod framework {
    pub use cadcraft_ui_egui::framework::{
        apply_frame, before_ui, close_path_with, draws_title_row, escape_pressed, install, install_headless, take_escape, widget_has_keyboard,
    };
}

/// The graphics surface and its sample counts.
pub mod gpu {
    pub use cadcraft_ui_egui::gpu::{install_with_samples, supported_samples, surface_config};
}

/// The interface language and its lookup.
pub mod i18n {
    pub use cadcraft_ui_egui::i18n::{LANGUAGES, Preference, set_overlay, t, with_language};
}

/// CADCraft's drawn icons.
pub mod icons {
    pub use cadcraft_ui_egui::icons::{Icon, paint};
}

/// Extra tabs in the tool palettes.
pub mod palettes {
    pub use cadcraft_ui_egui::palettes::{ExtraTool, ExtraToolGroup, ExtraToolTab};
}

/// On and off switches read from the environment.
pub mod switch {
    pub use cadcraft_ui_egui::switch::Switch;
}

/// Light and dark, and the interface fonts.
pub mod theme {
    pub use cadcraft_ui_egui::theme::{ThemePref, can_show, font_definitions, load_fonts};
}

/// Who draws the title bar.
pub mod title_bar {
    pub use cadcraft_ui_egui::title_bar::decide;
}
