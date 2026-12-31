//! `ecad-desktop`: the ECAD desktop program. It runs ecad-app's [`ecad_app::shell::app::App`] in an
//! eframe window.
//!
//! Usage: `ecad-desktop [--snapshots <dir>] [--control <port>] [<project.ecadproj>]` (see
//! [`ecad_desktop::args`]).
//!
//! With a project file, the app opens it; otherwise Home shows, or the work left in a project that had no file yet.
//! `--snapshots <dir>` enables exporting inspector snapshots (a banner button, before a project is
//! discarded, and at exit). Snapshots are diagnostic files, not saved projects.
//! See `docs/user/quick-start.md` for building, running and trying the app by hand.
//!
//! `ECAD_STARTUP_TIMING=1` prints start-up timing marks on stderr and writes them to
//! `ecad-startup-<time>.json` in the snapshots folder (or the temp folder); see [`ecad_desktop::startup`].
//!
//! Release builds on Windows open no console window beside the app;
//! their `--help`, `--version` and usage errors are then not shown (use a debug build).
#![cfg_attr(all(target_os = "windows", not(debug_assertions)), windows_subsystem = "windows")]
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

use craft_platform::appearance::{self, SystemReader};
use ecad_app::shell::app::{App, TITLE};
use ecad_desktop::startup::{Adapter, StartupTiming, Step, preferred_folder};
use ecad_desktop::surface;
use ecad_desktop::window::{self, STENCIL_BITS};
use ecad_desktop::{Invocation, USAGE, parse_args, switch};
use eframe::egui;

/// The app, start-up timing, the first launch's fit, the system's animation and light or dark setting (read
/// once a frame into `CadApp::system_animations`, so reduced motion stills what moves, and `App::computer_dark`, which the
/// Auto theme follows), and the
/// system's file pickers the app asks for (shown at the end of each frame, never blocking it), and the window's last state
/// that can be restored.
struct Desktop(App, Option<Timing>, window::FirstFit, SystemReader, craft_dialogs::service::FilePanels, window::LastWindow);

/// Start-up timing still running (only with `ECAD_STARTUP_TIMING` on).
struct Timing {
    marks: StartupTiming,
    /// Where the JSON should go (the snapshots folder); the temp folder otherwise.
    dir: Option<std::path::PathBuf>,
    /// Whether the first full `ui` pass has been marked.
    built: bool,
}

impl eframe::App for Desktop {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // The first launch grows to fit its monitor, once (a restored window keeps its size).
        if self.2.pending() {
            for c in self.2.commands(&ctx.input(|i| i.viewport().clone())) {
                ctx.send_viewport_cmd(c);
            }
        }
        self.5.look(ctx);
        // What the desktop's own setting says wins; where none is watched, what the window is told.
        if let Some(theme) = ctx.system_theme() {
            self.3.report_theme(if theme == egui::Theme::Dark { appearance::Theme::Dark } else { appearance::Theme::Light });
        }
        let system = self.3.read();
        self.0.cad.system_animations = system.reduced_motion.map(|reduced| !reduced);
        self.0.computer_dark = system.theme.map(|theme| theme == appearance::Theme::Dark);
        self.0.logic(ctx);
    }
    fn raw_input_hook(&mut self, ctx: &egui::Context, _raw: &mut egui::RawInput) {
        // Called at the start of every frame, logic-only ones (minimised or occluded) included. A
        // full `ui` pass is painted and presented in the same frame, so the first call after it
        // follows the first present.
        if let Some(t) = &mut self.1
            && t.built
        {
            t.marks.mark(Step::FirstPresent);
            t.marks.finish(t.dir.as_deref());
            self.1 = None;
        }
        // The page view's part of the craft-ui runtime: what it gathered since the last frame, and
        // this frame's root values.
        self.0.cad.before_input(ctx);
    }
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        // The runtime's native window, first in each pass.
        craft_ui::shell::embed::before_ui(ui.ctx(), &*frame);
        self.0.ui(ui);
        // The picker the app asked for this frame, owned by the window; its answer comes on a later frame.
        self.4.pump(Some(&*frame));
        if let Some(t) = &mut self.1
            && !t.built
        {
            t.built = true;
            t.marks.mark(Step::FirstUpdate);
        }
    }
    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        // eframe has just put the window's state here; a minimised window's is not one to open with.
        let saving = storage.get_string(window::WINDOW_KEY);
        if let Some(last) = self.5.keep(saving.as_deref()) {
            storage.set_string(window::WINDOW_KEY, last);
        }
        // The shell state and page views, only when they changed (eframe calls this
        // every `auto_save_interval` and on exit).
        let (shell, views) = self.0.shell.to_save();
        if let Some(s) = shell {
            storage.set_string(ecad_app::shell::state::SHELL_KEY, s);
        }
        if let Some(v) = views {
            storage.set_string(ecad_app::shell::state::VIEWS_KEY, v);
        }
        // The symbol builder's drafts.
        if let Some(d) = self.0.library.to_save() {
            storage.set_string(ecad_app::library::draft::DRAFTS_KEY, d);
        }
        // The title block editor's drafts.
        if let Some(d) = self.0.library.tb.to_save() {
            storage.set_string(ecad_app::title_blocks::draft::DRAFTS_KEY, d);
        }
    }
    fn auto_save_interval(&self) -> std::time::Duration {
        // Saved on change, debounced to once a second.
        std::time::Duration::from_secs(1)
    }
    fn on_exit(&mut self) {
        // Closed before the first present: keep the marks reached so far.
        if let Some(t) = self.1.take() {
            t.marks.finish(t.dir.as_deref());
        }
        self.0.on_exit();
    }
    fn persist_egui_memory(&self) -> bool {
        false
    }
}

fn main() -> eframe::Result {
    // Verify mode: the model reads no environment, so the program passes the switch in.
    ecad_model::document::ledger::set_verify_invariants(ecad_model::document::ledger::verify_switch_on(
        std::env::var_os("ECAD_VERIFY_INVARIANTS").as_deref(),
    ));
    let mut timing = StartupTiming::from_env();
    let (snapshots, project, control) = match parse_args(std::env::args_os().skip(1)) {
        Ok(Invocation::Run { snapshots, project, control }) => (snapshots, project, control),
        Ok(Invocation::Help) => {
            println!("{USAGE}");
            return Ok(());
        }
        Ok(Invocation::Version) => {
            println!("ecad-desktop {}", ecad_app::shell::title_bar::VERSION);
            return Ok(());
        }
        Err(e) => {
            eprintln!("{e}\n\n{USAGE}");
            std::process::exit(2);
        }
    };
    ecad_app::shell::host::install(ecad_desktop::host::host());
    // Before the engine's command list is first built.
    ecad_engine::install();
    // Asking ports can take a while, so not on the way to the window.
    std::thread::spawn(|| ecad_engine::agent::channel::clear_left(&ecad_engine::agent::channel::app()));
    // The sheet font for the page, before any text is drawn.
    ecad_app::canvas::register_sheet_faces();
    if let Some(t) = &mut timing {
        t.mark(Step::Install);
    }
    let surface = surface::config(switch(surface::VSYNC, std::env::var(surface::VSYNC).ok().as_deref()), cfg!(all(unix, not(target_os = "macos"))));
    // The window's size and position are remembered between sessions.
    let restored = window::restored_window();
    let restoring = restored.is_some();
    let mut options = window::options(restoring);
    let frame = window::frame();
    if let Some(decision) = &frame {
        options.viewport = craft_window::policy::apply(options.viewport, &decision.frame);
    }
    options.wgpu_options = eframe::egui_wgpu::WgpuConfiguration::default().with_surface_config(surface);
    // Large command previews outgrow wgpu's default buffer cap.
    if let eframe::egui_wgpu::WgpuSetup::CreateNew(create) = &mut options.wgpu_options.wgpu_setup {
        let base = std::sync::Arc::clone(&create.device_descriptor);
        create.device_descriptor = std::sync::Arc::new(move |adapter| {
            let mut d = base(adapter);
            d.required_limits.max_buffer_size = d.required_limits.max_buffer_size.max(adapter.limits().max_buffer_size);
            d
        });
    }
    // Smooth edges on the sheet: 4 samples per pixel where the adapter offers them, else 1.
    let stencil = eframe::egui_wgpu::depth_format_from_bits(0, STENCIL_BITS);
    let samples = ecad_desktop::samples::choose(&options.wgpu_options.wgpu_setup, stencil);
    options.multisampling = u16::try_from(samples).unwrap_or(1);
    if let Some(t) = &mut timing {
        t.mark(Step::RunNative);
    }
    eframe::run_native(
        TITLE,
        options,
        Box::new(move |cc| {
            // The snapshots folder, if any (only looked at when timing).
            let snapshots_for_timing = timing.as_ref().and(snapshots.clone());
            if let Some(t) = &mut timing {
                t.mark(Step::Creator);
                if let Some(rs) = &cc.wgpu_render_state {
                    let info = rs.adapter.get_info();
                    t.set_adapter(Adapter {
                        backend: format!("{:?}", info.backend),
                        name: info.name,
                        device_type: format!("{:?}", info.device_type),
                    });
                }
            }
            // The craft-ui runtime the page view runs on, before the first pass, with the
            // frame decided above. The runtime's close path runs in `App::logic` with ECAD's quit as
            // its decision: what is left goes into the file first.
            let draws_buttons = window::draws_buttons(frame.as_ref(), cc.egui_ctx.os().is_mac());
            ecad_app::shell::runtime::install(&cc.egui_ctx, window::APP_ID, frame)?;
            let mut app = App::start(snapshots, project.as_deref(), timing.as_mut())?;
            app.shell.window_buttons = draws_buttons;
            app.cad.services = ecad_desktop::host::services(app.save_as_flag());
            // The shell's remembered state and page views.
            let stored = |k: &str| cc.storage.and_then(|s| s.get_string(k));
            app.shell.load(stored(ecad_app::shell::state::SHELL_KEY).as_deref(), stored(ecad_app::shell::state::VIEWS_KEY).as_deref());
            app.library.load(stored(ecad_app::library::draft::DRAFTS_KEY).as_deref());
            app.library.tb.load(stored(ecad_app::title_blocks::draft::DRAFTS_KEY).as_deref());
            // The computer's languages, for the Auto interface language.
            app.cad.system_languages = sys_locale::get_locales().collect();
            // Agent access on for this run (not remembered).
            if let Some(port) = control {
                app.agent.control_flag(port);
            }
            if let Some(rs) = &cc.wgpu_render_state {
                app.cad.set_wgpu_with_samples(rs, stencil, samples);
            }
            if let Some(t) = &mut timing {
                t.mark(Step::SetWgpu);
            }
            let timing =
                timing.map(|marks| Timing { marks, dir: preferred_folder(snapshots_for_timing.as_deref(), app.files.home.as_deref()), built: false });
            let wake = cc.egui_ctx.clone();
            let animations = SystemReader::start(move || wake.request_repaint());
            let wake = cc.egui_ctx.clone();
            ecad_desktop::host::install_exchange_folder(&mut app);
            if let Some(way) = ecad_desktop::twincat::way() {
                app.set_plc_way(way);
            }
            if let Some(way) = ecad_desktop::opcua::way() {
                app.set_opc_ua_way(way);
            }
            let panels = ecad_desktop::host::install_pickers(&mut app, craft_host::Wake::new(move || wake.request_repaint()));
            Ok(Box::new(Desktop(app, timing, window::FirstFit::new(restoring), animations, panels, window::LastWindow::new(restored))))
        }),
    )
}
