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
//! Of a maximised window eframe saves the place its normal window had, which may be on another screen, and opens it maximised there.
//! So that place is kept on the screen the window is seen on ([`Screen`]). A screen that is gone is eframe's to handle: it puts the
//! window on one that is there.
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
use serde::{Deserialize, Serialize};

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

/// The window state as eframe writes it. One with anything else in it is not read, and so stays as it is.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Saved {
    normal_geometry: Normal,
    fullscreen: bool,
    maximized: bool,
}

/// The window when it is neither maximised nor fullscreen.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Normal {
    outer_position_pixels: Option<Xy>,
    scale_factor: f32,
    inner_size_points: Xy,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Xy {
    x: f32,
    y: f32,
}

/// The screen a maximised or fullscreen window fills.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Screen {
    /// The window on it, in pixels of the desktop.
    pixels: egui::Rect,
    /// How many pixels a point has there, without the app's zoom.
    scale: f32,
    /// The app's zoom.
    zoom: f32,
}

impl Screen {
    /// The screen the main window fills now, if it does.
    fn of(ctx: &egui::Context) -> Option<Screen> {
        // Read first: `input` holds the lock that this needs.
        let zoom = ctx.zoom_factor();
        ctx.input(|i| {
            let info = i.viewport();
            Screen::filled(info, info.native_pixels_per_point.unwrap_or(1.0), zoom)
        })
    }

    /// The screen the window `info` tells of fills; `None` for one that is normal or minimised.
    fn filled(info: &egui::ViewportInfo, scale: f32, zoom: f32) -> Option<Screen> {
        let fills = info.maximized == Some(true) || info.fullscreen == Some(true);
        let points = info.outer_rect.filter(|_| fills && info.minimized != Some(true))?;
        let pixels = points * (scale * zoom);
        (pixels.is_finite() && pixels.is_positive()).then_some(Screen { pixels, scale, zoom })
    }

    /// `state` with its normal window in the middle of this screen, when the window is not normal and that one is elsewhere.
    fn holding(&self, state: &str) -> Option<String> {
        let mut saved: Saved = ron::from_str(state).ok()?;
        let normal = &mut saved.normal_geometry;
        let size = |scale: f32| egui::vec2(normal.inner_size_points.x, normal.inner_size_points.y) * (scale * self.zoom);
        let is_here = |at: Xy| self.pixels.contains(egui::pos2(at.x, at.y) + size(normal.scale_factor) / 2.0);
        if !(saved.maximized || saved.fullscreen) || normal.outer_position_pixels.is_some_and(is_here) {
            return None;
        }
        let at = (self.pixels.center() - size(self.scale) / 2.0).max(self.pixels.min).round();
        normal.outer_position_pixels = Some(Xy { x: at.x, y: at.y });
        normal.scale_factor = self.scale;
        ron::to_string(&saved).ok()
    }
}

/// Whether the window can be opened as the saved `state` says: its size when not maximized is not below [`MIN_SIZE`]. One
/// eframe cannot read is left to eframe, which then restores nothing.
fn usable(state: &str) -> bool {
    /// A window of the smallest size is not a whole number of points at every scale.
    const ROUNDING: f32 = 1.0;
    let Ok(saved) = ron::from_str::<Saved>(state) else { return true };
    let size = saved.normal_geometry.inner_size_points;
    size.x >= MIN_SIZE[0] - ROUNDING && size.y >= MIN_SIZE[1] - ROUNDING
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

/// The last window state worth restoring, so that closing a minimised window does not lose its size and place, nor a maximised one its screen.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LastWindow {
    state: Option<String>,
    screen: Option<Screen>,
}

impl LastWindow {
    /// `restored`: what this session opened with ([`restored_window`]).
    pub fn new(restored: Option<String>) -> Self {
        Self { state: restored, screen: None }
    }

    /// Call once a frame.
    pub fn look(&mut self, ctx: &egui::Context) {
        self.seen(Screen::of(ctx));
    }

    fn seen(&mut self, screen: Option<Screen>) {
        self.screen = screen.or(self.screen);
    }

    /// Call at each save with the state eframe is about to write; returns the one to write instead, if another.
    pub fn keep(&mut self, saving: Option<&str>) -> Option<String> {
        let state = saving?;
        if !usable(state) {
            return self.state.clone();
        }
        let moved = self.screen.and_then(|s| s.holding(state));
        let keep = moved.as_deref().unwrap_or(state);
        if self.state.as_deref() != Some(keep) {
            self.state = Some(keep.to_string());
        }
        moved
    }
}

/// Who draws the window's frame, decided once before the window opens: `None` leaves it to the desktop. ECAD draws it on Windows and on
/// Linux, so that its title bar is the window's only one; a tiling desktop keeps its own frame, and so does macOS. `ECADCRAFT_TITLEBAR`
/// (`app` or `system`) decides over all of them.
pub fn frame() -> Option<Decision> {
    let decision = policy::decide_for(craft_window::Prefix::new("ECADCRAFT"), Backend::from_env(), TitleBarPref::Integrated);
    (!cfg!(target_os = "macos") || decision.overridden.is_some()).then_some(decision)
}

/// Whether ECAD's title bar carries the window's buttons under `frame`: the frame is ECAD's, and not on macOS, where
/// the system's buttons sit over it.
pub fn draws_buttons(frame: Option<&Decision>, mac: bool) -> bool {
    !mac && frame.is_some_and(|d| !matches!(d.frame, Frame::Native))
}

/// The main window's options. `restoring`: a window state saved by the last session is restored
/// instead of opening centred.
pub fn options(restoring: bool) -> eframe::NativeOptions {
    let icon = ecad_app::shell::brand::window_icon().map(|(rgba, [width, height])| egui::IconData { rgba, width, height });
    eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_icon(icon.unwrap_or_default())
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
    use super::{
        DEFAULT_SIZE, FirstFit, LastWindow, MIN_SIZE, Saved, Screen, Xy, draws_buttons, fit_to_monitor, options, saved_window,
        without_unusable_window,
    };
    use craft_window::policy::{Backend, Desktop, DesktopKind, Os, Runtime, TitleBarPref, WindowKind, decide};
    use std::time::Duration;

    use eframe::egui::{Context, RawInput, Rect, ViewportCommand, ViewportId, ViewportInfo, pos2, vec2};

    /// Left panel, tool strip, main view's minimum and right panel at their defaults.
    const THREE_REGIONS: f32 = 264.0 + 48.0 + 760.0 + 340.0;

    #[test]
    fn on_linux_the_top_bar_is_ecads_but_on_a_tiling_desktop_or_when_asked() {
        let ours = |kind, backend, asked| {
            let desktop = Desktop { kind, ssd: None, gtk_theme: None, icon_theme: None };
            let d = decide(Os::Linux, Runtime::Native, backend, &desktop, WindowKind::Main, TitleBarPref::Integrated, asked);
            draws_buttons(Some(&d), false)
        };
        for backend in [Backend::X11, Backend::Wayland] {
            for kind in [DesktopKind::Gnome, DesktopKind::Kde, DesktopKind::Other] {
                assert!(ours(kind, backend, None), "{kind:?} on {backend:?}");
                assert!(!ours(kind, backend, Some("system")), "{kind:?} on {backend:?}, asked for the desktop's");
            }
            assert!(!ours(DesktopKind::Tiling, backend, None), "a tiling desktop on {backend:?}");
            assert!(ours(DesktopKind::Tiling, backend, Some("app")), "a tiling desktop on {backend:?}, asked for ECAD's");
        }
    }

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

    /// A maximised window as egui tells of it, over the screen's edges by its border. `rect` is in pixels.
    fn maximised(min: [f32; 2], max: [f32; 2], scale: f32) -> Option<Screen> {
        let outer_rect = Some(Rect::from_min_max(min.into(), max.into()) / scale);
        Screen::filled(&ViewportInfo { maximized: Some(true), outer_rect, ..Default::default() }, scale, 1.0)
    }

    #[test]
    fn a_maximised_window_comes_back_on_the_screen_it_was_on() {
        // The laptop's screen at 150 %, and a second one to the left of it at 100 %.
        let laptop = maximised([-11.0, -11.0], [1931.0, 1151.0], 1.5);
        let second = maximised([-2568.0, -8.0], [8.0, 1408.0], 1.0);
        let on_laptop = state("Some((x:100.0,y:60.0))", "1.5", "(x:1000.0,y:600.0)", true);
        let mut last = LastWindow::new(None);
        last.seen(laptop);
        assert_eq!(last.keep(Some(&on_laptop)), None, "its normal window is on that screen already");
        last.seen(second);
        let kept = last.keep(Some(&on_laptop)).expect("the normal window goes to the screen the other is on");
        let kept_state: Saved = ron::from_str(&kept).unwrap();
        let normal = kept_state.normal_geometry;
        assert!(kept_state.maximized);
        assert_eq!((normal.scale_factor, normal.inner_size_points), (1.0, Xy { x: 1000.0, y: 600.0 }));
        assert_eq!(normal.outer_position_pixels, Some(Xy { x: -1780.0, y: 400.0 }), "in its middle");
        assert_eq!(last.keep(Some(&kept)), None, "it stays there");
        // Minimised from there and closed: neither says anything of the screen.
        last.seen(Screen::filled(&ViewportInfo { minimized: Some(true), maximized: Some(true), ..Default::default() }, 1.0, 1.0));
        assert_eq!(last.keep(Some(&state("None", "1.0", "(x:0.0,y:0.0)", false))), Some(kept));
        // A normal window is saved where it stands.
        assert_eq!(last.keep(Some(&state("Some((x:100.0,y:60.0))", "1.5", "(x:1000.0,y:600.0)", false))), None);
    }

    /// egui's context has one lock, so a reading that asks it for two things at once waits on itself for ever and no window shows.
    #[test]
    fn the_screen_is_read_from_a_running_frame() {
        let (tell, told) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let ctx = Context::default();
            ctx.set_zoom_factor(1.25);
            let outer_rect = Some(Rect::from_min_max(pos2(0.0, 0.0), pos2(1536.0, 864.0)));
            let info = ViewportInfo { maximized: Some(true), native_pixels_per_point: Some(1.5), outer_rect, ..Default::default() };
            let input = RawInput { viewports: [(ViewportId::ROOT, info)].into_iter().collect(), ..Default::default() };
            let mut last = LastWindow::new(None);
            ctx.run_ui(input, |ui| last.look(ui.ctx())).textures_delta.clear();
            tell.send(last.screen)
        });
        let screen = told.recv_timeout(Duration::from_secs(20)).expect("the frame ends");
        let pixels = Rect::from_min_max(pos2(0.0, 0.0), pos2(2880.0, 1620.0));
        assert_eq!(screen, Some(Screen { pixels, scale: 1.5, zoom: 1.25 }));
    }

    #[test]
    fn a_normal_window_larger_than_the_screen_starts_at_its_corner() {
        let mut last = LastWindow::new(None);
        last.seen(maximised([1920.0, 0.0], [2944.0, 768.0], 1.0));
        let kept = last.keep(Some(&state("Some((x:0.0,y:0.0))", "1.0", "(x:1680.0,y:940.0)", true))).unwrap();
        let kept: Saved = ron::from_str(&kept).unwrap();
        assert_eq!(kept.normal_geometry.outer_position_pixels, Some(Xy { x: 1920.0, y: 0.0 }));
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
