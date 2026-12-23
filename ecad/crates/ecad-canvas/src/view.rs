//! The page view: CADCraft's canvas, and what it shares with the window around it: language, theme, fonts, tool
//! palettes and the closing question.
//!
//! Excluded: ECAD's own shell, panels and widgets (`ecad-app`, `ecad-widgets`).

pub use cadcraft_ui_egui::{CadApp, ControlRequest, Embedding, PendingReply, Services, now_ms};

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

/// Who has the keyboard: the drawing, or a widget.
pub mod framework {
    pub use cadcraft_ui_egui::framework::widget_has_keyboard;
}

/// The interface language and its lookup.
pub mod i18n {
    pub use cadcraft_ui_egui::i18n::{LANGUAGES, Preference, set_overlay, t, with_language};
}

/// Extra tabs in the tool palettes.
pub mod palettes {
    pub use cadcraft_ui_egui::palettes::{ExtraTool, ExtraToolGroup, ExtraToolTab};
}

/// Light and dark, and the interface fonts.
pub mod theme {
    pub use cadcraft_ui_egui::theme::{ThemePref, can_show, font_definitions};
}
