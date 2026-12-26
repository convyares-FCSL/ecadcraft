//! The app's main window: size, placement, and remembering them between sessions.
//!
//! eframe saves the window's size, position and maximized state in its storage file (`app.ron`,
//! under [`APP_ID`]) and restores them at the next launch. The first launch opens centred; a later
//! one goes back where the window was (centring would move it). egui's own memory is not kept.
//!
//! Windows gives a minimised window no size and a place off every screen, and eframe saves that. So a size below
//! [`MIN_SIZE`], which no one can give the window, is never kept: the state from before it stays saved ([`LastWindow`]),
//! and one found in the file at the start is taken out of it ([`without_unusable_window`]), as if none was saved.
//!
//! The first launch opens at [`DEFAULT_SIZE`] and then grows to the largest size that fits its
//! monitor ([`FirstFit`]), so the left panel, the main view and the open right panel all show on a
//! 1920 × 1080 screen. The shell's collapse rule still applies to a smaller window.
//!
//! This module excludes the wgpu surface and buffer settings, which `main` adds.

use std::collections::HashMap;

use craft_host::target::Backend;
use craft_window::policy::{self, Decision, Frame, TitleBarPref};
use eframe::egui;

/// The id eframe stores the app's window state under.
pub const APP_ID: &str = "ecad-desktop";

/// The key eframe saves the main window state under in its storage.
pub const WINDOW_KEY: &str = "window";

/// Stencil bits of the window's render pass.
pub const STENCIL_BITS: u8 = 8;

/// The first launch's inner size before it is fitted to the monitor (and when the monitor's size
/// is not known): wide enough for the shell's default left panel, tool strip, main view and open
/// right panel (264 + 48 + 760 + 340 = 1412), and inside a 1920 × 1080 screen
/// with its title bar and task bar.
pub const DEFAULT_SIZE: [f32; 2] = [1680.0, 940.0];

/// The smallest inner size the window may be given.
pub const MIN_SIZE: [f32; 2] = [900.0, 560.0];

/// Kept free of the monitor when the first launch fits it: a margin left and right, and room for
/// the title bar and a task bar or menu bar (egui knows the monitor's size, not its work area).
pub const MONITOR_MARGIN: [f32; 2] = [64.0, 120.0];

/// The largest inner size that fits a monitor of `monitor` points, never below [`MIN_SIZE`].
/// `None` for a size that is not finite or positive (unknown).
pub fn fit_to_monitor(monitor: egui::Vec2) -> Option<egui::Vec2> {
    if !(monitor.x.is_finite() && monitor.y.is_finite() && monitor.x > 0.0 && monitor.y > 0.0) {
        return None;
    }
    let w = (monitor.x - MONITOR_MARGIN[0]).max(MIN_SIZE[0]);
    let h = (monitor.y - MONITOR_MARGIN[1]).max(MIN_SIZE[1]);
    Some(egui::vec2(w, h))
}

/// Fits the first launch's window to its monitor, once (a restored window keeps its own size).
///
/// # Semantics
/// On the first frames the monitor's size is known, the window gets [`fit_to_monitor`]'s size and
/// stays centred where it was. If the size is not known within [`FirstFit::FRAMES`] frames, the
/// window keeps [`DEFAULT_SIZE`]. Either way it does nothing after that, so the user's own size is
/// what eframe saves.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FirstFit {
    frames_left: u8,
}

impl FirstFit {
    /// How many frames to wait for the monitor's size.
    pub const FRAMES: u8 = 10;

    /// `restoring`: the last session's window is restored, and nothing is changed.
    pub fn new(restoring: bool) -> Self {
        Self { frames_left: if restoring { 0 } else { Self::FRAMES } }
    }

    /// Whether it may still change the window.
    pub fn pending(&self) -> bool {
        self.frames_left > 0
    }

    /// Call once a frame with the main viewport's info; returns the commands to send (empty when
    /// there is nothing to do).
    pub fn commands(&mut self, info: &egui::ViewportInfo) -> Vec<egui::ViewportCommand> {
        if self.frames_left == 0 {
            return Vec::new();
        }
        self.frames_left -= 1;
        let Some(size) = info.monitor_size.and_then(fit_to_monitor) else { return Vec::new() };
        self.frames_left = 0;
        if info.maximized == Some(true) || info.fullscreen == Some(true) {
            return Vec::new();
        }
        let mut out = vec![egui::ViewportCommand::InnerSize(size)];
        // Keep the centre where eframe put it (on the window's own monitor), counting the frame
        // around the inner rect.
        if let (Some(outer), Some(inner)) = (info.outer_rect, info.inner_rect) {
            let frame = outer.size() - inner.size();
            let new_outer = size + frame.max(egui::Vec2::ZERO);
            let min = outer.center() - new_outer / 2.0;
            out.push(egui::ViewportCommand::OuterPosition(min));
        }
        out
    }
}

/// What eframe's storage file (`app.ron`) holds: a map of keys to strings. An unreadable or malformed file counts as
/// empty, as it does for eframe.
fn stored(app_ron: &str) -> HashMap<String, String> {
    ron::from_str(app_ron).unwrap_or_default()
}

/// Whether `app.ron` holds a saved main window state.
pub fn saved_window(app_ron: &str) -> bool {
    stored(app_ron).contains_key(WINDOW_KEY)
}

/// Whether the window can be opened as the saved `state` says: its size when not maximized is not below [`MIN_SIZE`]. One
/// eframe cannot read is left to eframe, which then restores nothing.
fn usable(state: &str) -> bool {
    /// A window of the smallest size is not a whole number of points at every scale.
    const ROUNDING: f32 = 1.0;
    let size = |axis: &str| {
        let state: ron::Value = ron::from_str(state).ok()?;
        match field(field(field(state, "normal_geometry")?, "inner_size_points")?, axis)? {
            ron::Value::Number(n) => Some(n.into_f64()),
            _ => None,
        }
    };
    let holds = |axis: &str, least: f32| size(axis).is_none_or(|s| s >= f64::from(least - ROUNDING));
    holds("x", MIN_SIZE[0]) && holds("y", MIN_SIZE[1])
}

/// The field `name` of a struct written as RON.
fn field(of: ron::Value, name: &str) -> Option<ron::Value> {
    let ron::Value::Map(fields) = of else { return None };
    fields.into_iter().find(|(k, _)| matches!(k, ron::Value::String(k) if k == name)).map(|(_, v)| v)
}

/// `app.ron` without a window state that must not be restored; `None` when there is none to take out.
pub fn without_unusable_window(app_ron: &str) -> Option<String> {
    let mut all = stored(app_ron);
    all.remove(WINDOW_KEY).filter(|state| !usable(state))?;
    ron::ser::to_string_pretty(&all, ron::ser::PrettyConfig::default()).ok()
}

/// The window state the last session saved and this one restores, once one that cannot be used is out of the file. Call
/// before the window opens.
pub fn restored_window() -> Option<String> {
    let file = eframe::storage_dir(APP_ID)?.join("app.ron");
    let text = std::fs::read_to_string(&file).ok()?;
    let Some(mended) = without_unusable_window(&text) else { return stored(&text).remove(WINDOW_KEY) };
    if let Err(e) = std::fs::write(&file, mended) {
        log::warn!("the saved window size could not be taken out of {}: {e}", file.display());
    }
    None
}

/// The last window state worth restoring, so that closing a minimised window does not lose its size and place.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LastWindow(Option<String>);

impl LastWindow {
    /// `restored`: what this session opened with ([`restored_window`]).
    pub fn new(restored: Option<String>) -> Self {
        Self(restored)
    }

    /// Call at each save with the state eframe is about to write; returns the one to write instead, if another.
    pub fn keep(&mut self, saving: Option<&str>) -> Option<String> {
        let state = saving?;
        if !usable(state) {
            return self.0.clone();
        }
        if self.0.as_deref() != Some(state) {
            self.0 = Some(state.to_string());
        }
        None
    }
}

/// Who draws the window's frame, decided once before the window opens: `None` leaves it to the desktop. ECAD draws it
/// only where the desktop draws none (GNOME on Wayland) or `ECADCRAFT_TITLEBAR` asks.
pub fn frame() -> Option<Decision> {
    let decision = policy::decide_for(craft_window::Prefix::new("ECADCRAFT"), Backend::from_env(), TitleBarPref::Integrated);
    (decision.desktop.ssd == Some(false) || decision.overridden.is_some()).then_some(decision)
}

/// Whether ECAD's title bar carries the window's buttons under `frame`: the frame is ECAD's, and not on macOS, where
/// the system's buttons sit over it.
pub fn draws_buttons(frame: Option<&Decision>, mac: bool) -> bool {
    !mac && frame.is_some_and(|d| !matches!(d.frame, Frame::Native))
}

/// The main window's options. `restoring`: a window state saved by the last session is restored
/// instead of opening centred.
pub fn options(restoring: bool) -> eframe::NativeOptions {
    eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(ecad_app::shell::app::TITLE)
            .with_inner_size(DEFAULT_SIZE)
            .with_min_inner_size(MIN_SIZE)
            .with_app_id(APP_ID),
        // Size, position and maximized state are kept between sessions; eframe keeps a restored
        // window on the monitors connected now.
        persist_window: true,
        // The first launch opens centred on its screen; later launches go back where the window
        // was. Wayland compositors place windows themselves.
        centered: !restoring,
        stencil_buffer: STENCIL_BITS,
        ..Default::default()
    }
}

#[cfg(test)]
mod tests {
    use super::{DEFAULT_SIZE, FirstFit, LastWindow, MIN_SIZE, fit_to_monitor, options, saved_window, without_unusable_window};
    use eframe::egui::{Rect, ViewportCommand, ViewportInfo, pos2, vec2};

    /// Left panel, tool strip, main view's minimum and right panel at their defaults.
    const THREE_REGIONS: f32 = 264.0 + 48.0 + 760.0 + 340.0;

    #[test]
    fn the_default_size_shows_the_right_panel_and_fits_1920_by_1080() {
        const { assert!(DEFAULT_SIZE[0] >= THREE_REGIONS) };
        const { assert!(DEFAULT_SIZE[0] <= 1920.0 && DEFAULT_SIZE[1] + 120.0 <= 1080.0) };
        let fit = fit_to_monitor(vec2(1920.0, 1080.0)).unwrap();
        assert!(fit.x >= THREE_REGIONS && fit.x <= 1920.0 && fit.y <= 1080.0 - 100.0, "{fit:?}");
        assert!(fit.x >= DEFAULT_SIZE[0] && fit.y >= DEFAULT_SIZE[1], "never smaller than the default on 1920 × 1080");
    }

    #[test]
    fn a_small_or_unknown_monitor() {
        assert_eq!(fit_to_monitor(vec2(800.0, 500.0)), Some(vec2(MIN_SIZE[0], MIN_SIZE[1])));
        for bad in [vec2(0.0, 1080.0), vec2(f32::NAN, 1080.0), vec2(1920.0, f32::INFINITY), vec2(-5.0, -5.0)] {
            assert_eq!(fit_to_monitor(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn the_first_launch_is_fitted_once_and_stays_centred() {
        let mut f = FirstFit::new(false);
        let mut info = ViewportInfo::default();
        // Before the monitor is known: nothing yet.
        assert!(f.commands(&info).is_empty() && f.pending());
        info.monitor_size = Some(vec2(1920.0, 1080.0));
        info.inner_rect = Some(Rect::from_min_size(pos2(121.0, 101.0), vec2(1680.0, 940.0)));
        info.outer_rect = Some(Rect::from_min_size(pos2(120.0, 70.0), vec2(1682.0, 972.0)));
        let c = f.commands(&info);
        let size = fit_to_monitor(vec2(1920.0, 1080.0)).unwrap();
        assert_eq!(c.first(), Some(&ViewportCommand::InnerSize(size)));
        let Some(ViewportCommand::OuterPosition(p)) = c.get(1) else { panic!("{c:?}") };
        let centre = *p + (size + vec2(2.0, 32.0)) / 2.0;
        assert!((centre - pos2(961.0, 556.0)).length() < 0.01, "{centre:?}");
        assert!(!f.pending() && f.commands(&info).is_empty(), "once: the user's own size is kept");
    }

    #[test]
    fn a_restored_or_maximized_window_is_left_alone() {
        let mut info = ViewportInfo { monitor_size: Some(vec2(1920.0, 1080.0)), ..Default::default() };
        assert!(FirstFit::new(true).commands(&info).is_empty());
        info.maximized = Some(true);
        let mut f = FirstFit::new(false);
        assert!(f.commands(&info).is_empty() && !f.pending());
    }

    #[test]
    fn an_unknown_monitor_keeps_the_default_size() {
        let mut f = FirstFit::new(false);
        for _ in 0..FirstFit::FRAMES {
            assert!(f.commands(&ViewportInfo::default()).is_empty());
        }
        assert!(!f.pending());
    }

    #[test]
    fn the_first_launch_opens_centred_and_saves_the_window() {
        let o = options(false);
        assert!(o.centered);
        assert!(o.persist_window);
    }

    #[test]
    fn a_saved_window_reopens_where_it_was() {
        let o = options(true);
        assert!(!o.centered, "centring would move a restored window");
        assert!(o.persist_window);
    }

    /// As `app.ron` holds it.
    fn state(at: &str, scale: &str, size: &str, maximized: bool) -> String {
        format!("(normal_geometry:(outer_position_pixels:{at},scale_factor:{scale},inner_size_points:{size}),fullscreen:false,maximized:{maximized})")
    }

    #[test]
    fn a_window_closed_while_minimised_is_saved_as_it_was_before() {
        let was = state("Some((x:2100.0,y:40.0))", "1.0", "(x:1680.0,y:940.0)", false);
        let mut last = LastWindow::new(Some(was.clone()));
        // What eframe reads from a minimised window, and what it makes of that at the next start.
        for bad in
            [state("Some((x:-32000.0,y:-32000.0))", "1.0", "(x:0.0,y:0.0)", false), state("Some((x:0.0,y:0.0))", "1.0", "(x:64.0,y:64.0)", false)]
        {
            assert_eq!(last.keep(Some(&bad)), Some(was.clone()), "the size and the place it had");
        }
        // One moved and made smaller since is what is kept.
        let now = state("Some((x:10.0,y:20.0))", "1.5", "(x:1000.0,y:600.0)", false);
        assert_eq!(last.keep(Some(&now)), None, "it is saved as it is");
        assert_eq!(last.keep(Some(&state("None", "1.5", "(x:0.0,y:0.0)", false))), Some(now));
        // With nothing known from before there is nothing to put in its place.
        assert_eq!(LastWindow::new(None).keep(Some(&state("None", "1.0", "(x:0.0,y:0.0)", false))), None);
    }

    #[test]
    fn a_maximised_window_is_kept_as_one_whatever_its_other_size_is() {
        let max = state("Some((x:0.0,y:0.0))", "1.0", "(x:1680.0,y:940.0)", true);
        let mut last = LastWindow::new(None);
        assert_eq!(last.keep(Some(&max)), None);
        assert_eq!(last.keep(Some(&state("None", "1.0", "(x:0.0,y:0.0)", false))), Some(max));
    }

    #[test]
    fn a_saved_size_below_the_smallest_is_not_restored() {
        let file = |window: &str| format!("{{\"window\": {window:?}, \"other\": \"{{}}\"}}");
        let bad = file(&state("Some((x:0.0,y:0.0))", "1.0", "(x:64.0,y:64.0)", false));
        let mended = without_unusable_window(&bad).expect("it is taken out");
        assert!(!saved_window(&mended), "so the window opens as at the first launch: {mended}");
        assert!(mended.contains("other"), "all else stays: {mended}");
        for good in [
            file(&state("Some((x:0.0,y:0.0))", "1.0", "(x:900.0,y:560.0)", false)),
            // The pixels of a smallest window are not whole points at 125 %.
            file(&state("Some((x:0.0,y:0.0))", "1.25", "(x:899.2,y:559.2)", false)),
            "{\"other\": \"{}\"}".to_string(),
            "not ron at all".to_string(),
        ] {
            assert_eq!(without_unusable_window(&good), None, "{good}");
        }
    }

    #[test]
    fn a_saved_window_is_read_from_app_ron() {
        assert!(saved_window(r#"{"other": "{}", "window": "(maximized: true)"}"#));
        assert!(!saved_window(r#"{"other": "{\"window\":1}"}"#), "a value mentioning it is not the key");
        assert!(!saved_window(""));
        assert!(!saved_window("{\"window\": "), "truncated");
        assert!(!saved_window("not ron at all"));
    }
}
