// Adapted from CADCraft, Copyright (c) 2026 ArtCraft Team and the CADCraft contributors, MIT OR Apache-2.0.
//! The page view: the active drawing on the screen, and what the mouse and the keyboard do to it.
//!
//! [`CadApp`] holds the drawings and the drawing area; an application draws it in a part of its window. The windows and
//! panels around it are the application's.

use std::ops::RangeInclusive;
use std::sync::Arc;
use std::sync::mpsc::Receiver;

use craft_automation::screenshot::Captures;
use serde_json::{Value, json};

use crate::own::session::{Input, Result, Session, resolve_alias};

mod animation;
mod beside;
pub mod canvas;
pub mod closing;
pub mod control;
mod cursor;
mod draw;
pub mod framework;
mod gpu;
mod grid;
mod grip_values;
mod grips;
pub mod i18n;
mod list;
pub mod measured;
pub mod navigate;
mod outline;
mod paint;
mod pictures;
mod press;
mod rebuild;
mod shortcuts;
mod state;
#[cfg(test)]
mod testing;
pub mod theme;
mod typing;
mod value_boxes;
mod value_entry;
pub mod wake;
pub mod words_box;
mod xf;

pub use control::{ControlRequest, PendingReply};
pub use gpu::supported_samples;

/// How large the interface can be.
const INTERFACE_SCALES: RangeInclusive<f32> = 0.5..=3.0;

/// Asks the person where to save, starting from a name; `None`: nowhere, or the application saves in its own way.
pub type PickSave = Box<dyn Fn(&str) -> Option<String>>;

/// What the application does for the page view.
#[derive(Default)]
pub struct Services {
    pub pick_save: Option<PickSave>,
}

/// What a person chose for the interface.
#[derive(Clone, Copy, Debug, Default)]
pub struct Interface {
    pub language: i18n::Preference,
}

/// What a person chose for the page view.
#[derive(Clone, Copy, Debug)]
pub struct Options {
    pub interface_scale: f32,
    pub colours: theme::Colours,
}

impl Default for Options {
    fn default() -> Self {
        Options { interface_scale: 1.0, colours: theme::Colours::default() }
    }
}

/// The drawings of a window and the page view of the active one.
pub struct CadApp {
    pub session: Session,
    pub ui: Interface,
    pub options: Options,
    pub services: Services,
    pub canvas: canvas::CanvasState,
    /// What is typed at a prompt.
    pub cmd: typing::Typing,
    /// The languages of the computer, most preferred first.
    pub system_languages: Vec<String>,
    /// Whether the computer's setting has things move; `None`: it does not say, so they do.
    pub system_animations: Option<bool>,
    /// Set when the window is to close.
    pub quit_requested: bool,
    /// Drawings being closed, one of them perhaps waiting for an answer.
    pub closing: Option<closing::Closing>,
    quit_confirmed: bool,
    control_rx: Option<Receiver<ControlRequest>>,
    captures: Captures,
    secondary_click: Option<egui::Pos2>,
    /// The next double-click on the page is the caller's: it opens no text to edit. Read once, by the next frame.
    pub leave_double_click: bool,
    /// The page is not on the screen, though its frame still runs: it takes no keys but Escape, which ends a command that asks.
    pub hidden: bool,
    gpu_faults: Arc<gpu::GpuFaults>,
    framework_host: Arc<craft_host::Host>,
    /// Clipboard commands the interface library caught for the page.
    fired_edits: Vec<&'static str>,
    /// The text of the paste it caught.
    fired_paste: Option<String>,
    shown_language: Option<&'static str>,
    shown_animations: Option<bool>,
}

impl CadApp {
    #[must_use]
    pub fn new(session: Session, services: Services) -> Self {
        CadApp {
            session,
            ui: Interface::default(),
            options: Options::default(),
            services,
            canvas: canvas::CanvasState { zoom_pending: true, ..canvas::CanvasState::default() },
            cmd: typing::Typing::default(),
            system_languages: Vec::new(),
            system_animations: None,
            quit_requested: false,
            closing: None,
            quit_confirmed: false,
            control_rx: None,
            captures: Captures::default(),
            secondary_click: None,
            leave_double_click: false,
            hidden: false,
            gpu_faults: Arc::default(),
            framework_host: framework::host(),
            fired_edits: Vec::new(),
            fired_paste: None,
            shown_language: None,
            shown_animations: None,
        }
    }

    /// Answers the requests that come through `rx`.
    #[must_use]
    pub fn with_control(mut self, rx: Receiver<ControlRequest>) -> Self {
        self.control_rx = Some(rx);
        self
    }

    /// Has the graphics card draw the page, in the window's main pass with that stencil buffer and that many samples.
    pub fn set_wgpu_with_samples(&mut self, rs: &egui_wgpu::RenderState, stencil: Option<egui_wgpu::wgpu::TextureFormat>, samples: u32) {
        self.canvas.gpu = Some(gpu::install(rs, &self.gpu_faults, stencil, samples));
        self.canvas.gpu_device = Some(rs.device.clone());
    }

    /// The code of the language the interface is shown in.
    #[must_use]
    pub fn language(&self) -> &'static str {
        self.ui.language.resolve(&self.system_languages)
    }

    #[must_use]
    pub fn shows_animations(&self) -> bool {
        self.system_animations.unwrap_or(true)
    }

    /// Where a right-click on the page was while no command ran; each is given once.
    pub fn take_secondary_click(&mut self) -> Option<egui::Pos2> {
        self.secondary_click.take()
    }

    /// Runs a command with its values given. A save that has no file asks for one. What the command says is printed.
    ///
    /// # Errors
    /// The command refuses or fails.
    pub fn run(&mut self, id: &str, params: Value) -> Result<Value> {
        let params = match self.save_place(id, params) {
            Some(params) => params,
            None => return Ok(Value::Null),
        };
        let done = self.session.execute(id, &params);
        match &done {
            Ok(v) => {
                for line in v.get("message").and_then(Value::as_str).unwrap_or_default().lines() {
                    self.session.echo(line);
                }
            }
            Err(e) => self.session.echo(e.to_string()),
        }
        done
    }

    /// The `params` of a command, with a file to save in added where one is needed; `None`: the person gave none.
    fn save_place(&self, id: &str, params: Value) -> Option<Value> {
        let saves = id == "saveas" || (id == "qsave" && self.session.state().is_ok_and(|st| st.path.is_none()));
        if !saves || params.get("path").is_some_and(|p| !p.is_null()) {
            return Some(params);
        }
        let title = self.session.state().map(|st| st.title.clone()).unwrap_or_default();
        let path = self.services.pick_save.as_ref().and_then(|pick| pick(&title))?;
        Some(json!({ "path": path }))
    }

    /// Whether `id` is one the window does itself, and does it.
    fn window_command(&mut self, id: &str) -> bool {
        match id {
            "close" => self.request_close(None),
            "qsave" | "saveas" => drop(self.run(id, Value::Null)),
            _ => return false,
        }
        true
    }

    /// Starts a command, which asks for what it needs.
    pub fn start(&mut self, id: &str) {
        if !self.window_command(id) {
            let started = self.session.start(id);
            self.told(started);
        }
    }

    /// Takes a typed line: a command, or an answer to the present prompt. Returns what is wrong with it.
    pub fn cmdline(&mut self, text: &str) -> Option<String> {
        if !self.session.prompting() {
            let word = text.trim();
            if !word.contains(char::is_whitespace) && self.window_command(&resolve_alias(word)) {
                return None;
            }
        }
        let e = self.session.cmdline(text).err()?.to_string();
        self.session.echo(e.as_str());
        Some(e)
    }

    /// Enter, as pressed on the page: the present prompt gets what was typed, or Enter itself.
    pub fn enter(&mut self) {
        typing::submit(self);
    }

    /// Ends the command, whatever it has taken so far; what was typed goes too.
    pub fn end_command(&mut self) {
        self.cmd.clear();
        self.session.cancel();
    }

    /// Escape, as pressed on the page: what was typed goes, and the command takes back its last step or ends.
    pub fn escape(&mut self) {
        self.cmd.clear();
        self.session.escape();
    }

    /// Answers the present prompt.
    fn give(&mut self, input: Input) {
        let answered = self.session.input(input);
        self.told(answered);
    }

    /// Prints what went wrong, if something did.
    fn told(&mut self, done: Result<()>) {
        if let Err(e) = done {
            self.session.echo(e.to_string());
        }
    }

    /// Call every frame, also while the window is hidden, before the first pass.
    pub fn logic(&mut self, ctx: &egui::Context) {
        self.take_requests(ctx);
        if let Some(fault) = self.gpu_faults.take() {
            self.session.echo(format!("The graphics card reported a fault: {}", fault.message));
            ctx.request_repaint();
        }
    }

    /// Draws the page in `ui` and takes its input.
    pub fn ui_embedded(&mut self, ui: &mut egui::Ui) {
        let language = self.language();
        i18n::with_language(language, || self.draw(ui, language));
        self.ask_for_pictures(ui.ctx());
    }

    fn draw(&mut self, ui: &mut egui::Ui, language: &'static str) {
        let ctx = &ui.ctx().clone();
        if ctx.current_pass_index() == 0 {
            self.begin_frame(ctx, language);
        } else {
            // The same frame drawn again: its wheel turned once.
            ctx.input_mut(|i| {
                i.smooth_scroll_delta = egui::Vec2::ZERO;
                i.raw.events.retain(|e| !matches!(e, egui::Event::MouseWheel { .. } | egui::Event::Zoom(_)));
            });
        }
        ui.painter().rect_filled(ui.max_rect(), 0.0, canvas::background());
        if self.session.docs.is_empty() {
            return;
        }
        framework::host_canvas(ctx, typing::tab_has_work(self));
        canvas::show(self, ui);
        words_box::show(self, ctx);
        canvas::focus_opened(self, ctx);
        framework::host_canvas(ctx, typing::tab_has_work(self));
    }

    fn begin_frame(&mut self, ctx: &egui::Context, language: &'static str) {
        if self.shown_language != Some(language) {
            // For screen readers.
            ctx.set_language(Some(language.to_string()));
            self.shown_language = Some(language);
        }
        theme::set_active(self.options.colours);
        let animate = self.shows_animations();
        if self.shown_animations != Some(animate) {
            animation::apply(ctx, animate);
            self.shown_animations = Some(animate);
        }
        if !animate {
            animation::unsmooth_scroll(ctx);
        }
        shortcuts::take(self, ctx);
        self.zoom_keys(ctx);
    }
}

/// A clock for measuring how long things take, in milliseconds.
#[must_use]
pub fn now_ms() -> f64 {
    static START: std::sync::OnceLock<web_time::Instant> = std::sync::OnceLock::new();
    START.get_or_init(web_time::Instant::now).elapsed().as_secs_f64() * 1000.0
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use super::*;
    use crate::own::session::command_specs;

    #[test]
    fn saving_a_drawing_without_a_file_asks_where_and_a_refusal_writes_nothing() {
        let asked = Rc::new(RefCell::new(Vec::new()));
        let log = Rc::clone(&asked);
        let pick_save: PickSave = Box::new(move |name: &str| {
            log.borrow_mut().push(name.to_string());
            None
        });
        let mut app = CadApp::new(Session::new(), Services { pick_save: Some(pick_save) });
        let title = app.session.state().unwrap().title.clone();
        app.start("qsave");
        app.cmdline("saveas");
        assert_eq!(app.run("qsave", Value::Null).unwrap(), Value::Null);
        assert_eq!(*asked.borrow(), vec![title; 3]);
        assert!(app.session.state().unwrap().path.is_none());
    }

    #[test]
    fn every_command_with_a_key_has_one_that_can_be_pressed() {
        for c in command_specs() {
            if let Some(key) = c.shortcut {
                assert!(shortcuts::parse(key).is_some(), "{}: {key}", c.id);
            }
        }
    }
}
