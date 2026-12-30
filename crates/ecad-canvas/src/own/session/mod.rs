// Adapted from CADCraft, Copyright (c) 2026 ArtCraft Team and the CADCraft contributors, MIT OR Apache-2.0.
//! Working on drawings: the open ones, the command that runs and what it asks, the selection, undo, and the owner hooks.
//!
//! # Semantics
//! - A command runs in one of two ways: at once from its parameters ([`Session::execute`]), or by asking, one [`Prompt`]
//!   after the other ([`Session::start`], then [`Session::input`]). Typed text goes through [`Session::cmdline`].
//! - A command is one undo step, whatever it changed. One that fails, panics or leaves a number that is not one changes
//!   nothing.
//! - A click with no command running selects ([`Session::idle_click`]); at "Select objects" it selects for the command.
//! - A drawing may have an owner that is asked about every change and keeps the history ([`DocumentOwner`]).
//! - Messages for the user go to the log ([`Session::echo`]).
//!
//! Excluded: the commands themselves (`own::cmd`), files, and the window.

mod command;
mod cursor;
mod owner;
mod point_words;
mod prompt;
mod run;
mod select;
mod settings;
mod state;
mod typed;

use std::sync::Arc as Shared;

pub use command::{
    CommandInfo, CommandSpec, Enabled, Factory, Run, always, command_specs, find_command, has_doc, has_selection, resolve_alias,
    set_extension_commands,
};
pub use owner::{
    ClipboardCopy, Commit, DocumentOwner, Extensions, MAX_MARK_SIZE, MAX_MARKS, Mark, MarkShape, OwnerRef, Provenance, Source, Standing, Start,
    Verdict,
};
pub use prompt::{Accept, Drag, HELD, Input, Interactive, Measured, Prompt, ReadIn, Says, Sized, Step, TypedFrom};
pub use run::Running;
pub use select::{Area, PendingWindow, SelectKind, SelectMode};
pub use settings::Settings;
pub use state::{DocState, Snapshot, View};
pub use typed::{from_degrees, parse_angle, parse_distance, parse_point, to_degrees};

use super::cmd::{Clip, Rectangles};
use super::doc::{Common, DocError, Drawing, EntityKind, Handle, Lineweight, color};
use super::geom::Vec2;
use super::snap::Deferred;
use super::snap::tracking::Tracker;

/// Why a command did not do what it was asked.
#[derive(Debug, thiserror::Error)]
pub enum EngineError {
    #[error("unknown command `{0}`")]
    UnknownCommand(String),
    #[error("command `{0}` is not available right now: {1}")]
    Disabled(String, String),
    #[error("invalid parameters for `{cmd}`: {msg}")]
    BadParams { cmd: String, msg: String },
    #[error("no active document")]
    NoDocument,
    #[error("{0}")]
    Other(String),
    /// The command panicked: a fault in the program.
    #[error("internal error in `{0}` (the drawing was kept as it was): {1}")]
    Internal(String, String),
}

impl From<DocError> for EngineError {
    fn from(e: DocError) -> Self {
        EngineError::Other(e.to_string())
    }
}

pub type Result<T> = std::result::Result<T, EngineError>;

/// Lines the log keeps, and how many go at once when it is full.
const LOG: (usize, usize) = (5000, 1000);

/// The open drawings and what is being done to them.
#[derive(Default)]
pub struct Session {
    pub docs: Vec<DocState>,
    /// Which drawing is in front.
    pub active: usize,
    /// Goes up when another drawing comes to the front, or one opens or closes.
    pub doc_epoch: u64,
    pub settings: Settings,
    /// The command that is asking.
    pub running: Option<Running>,
    /// The command it interrupted (ZOOM inside LINE).
    pub suspended: Option<Running>,
    /// How many commands have started.
    pub commands_started: u64,
    /// How many answers have been given.
    pub inputs: u64,
    /// What Enter repeats.
    pub last_command: Option<String>,
    /// The last point given; `@` goes from it.
    pub last_point: Vec2,
    /// Where the cursor is on the page, after snaps.
    pub cursor: Vec2,
    /// Where the pointer was and where the grid put the cursor for it ([`Session::pointed_at`]).
    pointed: Option<(Vec2, Vec2)>,
    /// The tangent or perpendicular snap under the cursor, when the running command can use one.
    pub cursor_deferred: Option<Deferred>,
    /// The points the cursor rested on, and the paths from them.
    pub tracker: Tracker,
    /// Words typed to help give a point, last one last.
    point_words: Vec<point_words::PointWord>,
    /// The last angle ROTATE turned by and factor SCALE scaled by, offered again.
    pub last_angle: f64,
    pub last_factor: f64,
    /// How the last rectangle was drawn; the next starts so.
    pub(in crate::own) rectangles: Rectangles,
    /// The last ARRAY went round a point; the next is offered so.
    pub(in crate::own) array_polar: bool,
    /// What was copied last, in any of the drawings.
    pub clipboard: Option<Shared<Clip>>,
    pub shift_down: bool,
    pub ctrl_down: bool,
    /// The window's width and height, in pixels.
    pub viewport_px: (f64, f64),
    /// A selection window with one corner given.
    pub pending_window: Option<PendingWindow>,
    /// A typed way to select, collecting its points.
    pub select_mode: Option<SelectMode>,
    /// The next selection also ends the prompt ("SIngle").
    select_single: bool,
    /// What the last answer at "Select objects" went round, when it was a window or polygon.
    pub(in crate::own) selected_area: Option<Area>,
    /// A shape named for the point it is picked at ([`Session::input_object`]).
    pick_hint: Option<(Handle, Vec2)>,
    /// The shapes no click, window or "all" selects.
    pub left_out: std::collections::HashSet<Handle>,
    /// What was said to the user, last line last.
    pub log: Vec<String>,
    echoed: u64,
    untitled: u32,
    /// The owners of drawings.
    pub ext: Extensions,
}

impl Session {
    /// With one empty drawing open.
    pub fn new() -> Self {
        let mut s = Session::empty();
        s.new_drawing();
        s
    }

    /// With no drawing open.
    pub fn empty() -> Self {
        Session { viewport_px: (1200.0, 800.0), last_factor: 1.0, ..Session::default() }
    }

    /// The drawing in front.
    pub fn state(&self) -> Result<&DocState> {
        self.docs.get(self.active).ok_or(EngineError::NoDocument)
    }
    pub fn state_mut(&mut self) -> Result<&mut DocState> {
        self.docs.get_mut(self.active).ok_or(EngineError::NoDocument)
    }
    pub fn doc(&self) -> Result<&Drawing> {
        Ok(&self.state()?.doc)
    }
    /// The drawing, to change it.
    pub fn doc_mut(&mut self) -> Result<&mut Drawing> {
        let st = self.state_mut()?;
        st.revision += 1;
        Ok(Shared::make_mut(&mut st.doc))
    }

    /// The settings, with the snap and grid steps of the drawing in front.
    pub fn drafting_settings(&self) -> Settings {
        let mut settings = self.settings.clone();
        if let Ok(d) = self.doc() {
            settings.snapunit = d.header.snap_unit();
            settings.gridunit = d.header.grid_unit();
        }
        settings
    }

    pub fn selection(&self) -> Vec<Handle> {
        self.state().map(|s| s.selection.clone()).unwrap_or_default()
    }
    /// Selects these and nothing else.
    pub fn set_selection(&mut self, handles: Vec<Handle>) {
        if let Ok(st) = self.state_mut() {
            let mut seen = std::collections::HashSet::new();
            st.selection = handles.into_iter().filter(|h| seen.insert(*h)).collect();
        }
    }
    /// What a command worked on becomes "Previous".
    pub fn remember_selection(&mut self, handles: &[Handle]) {
        if let Ok(st) = self.state_mut() {
            st.previous_selection = handles.to_vec();
        }
    }

    /// Says something to the user.
    pub fn echo(&mut self, message: impl Into<String>) {
        self.log.push(message.into());
        self.echoed = self.echoed.saturating_add(1);
        if self.log.len() > LOG.0 {
            self.log.drain(..LOG.1);
        }
    }
    /// How much has been said so far, for [`Session::log_since`].
    pub fn log_mark(&self) -> u64 {
        self.echoed
    }
    /// What was said since `mark`, as far as the log still has it.
    pub fn log_since(&self, mark: u64) -> &[String] {
        let new = usize::try_from(self.echoed.saturating_sub(mark)).unwrap_or(usize::MAX);
        self.log.get(self.log.len().saturating_sub(new)..).unwrap_or_default()
    }

    /// The look a new shape gets: the drawing's current layer, colour and line.
    pub fn current_common(&self) -> Common {
        let Ok(d) = self.doc() else { return Common::default() };
        let h = &d.header;
        let index = i16::try_from(h.i64("CECOLOR", 256)).unwrap_or(256);
        let exact = h.get("CECOLOR_RGB").and_then(|v| v.as_i64()).and_then(|v| u32::try_from(v).ok());
        Common {
            layer: h.str("CLAYER", "0"),
            color: exact.map_or(color::Color::from_aci(index), |rgb| color::Color::True(color::Rgb::from_u32(rgb))),
            linetype: h.str("CELTYPE", "ByLayer"),
            lineweight: Lineweight::from_dxf(i16::try_from(h.i64("CELWEIGHT", -1)).unwrap_or(-1)),
            ltscale: h.f64("CELTSCALE", 1.0),
            ..Common::default()
        }
    }
    /// Draws a new shape in the current look.
    pub fn add_entity(&mut self, kind: EntityKind) -> Result<Handle> {
        let common = self.current_common();
        Ok(self.doc_mut()?.add(common, kind))
    }

    /// How much of the page one pixel shows.
    pub fn pixel_size(&self) -> f64 {
        self.state().map(DocState::view).unwrap_or_default().height / self.viewport_px.1.max(1.0)
    }
    /// How much wider than high the window is.
    pub(in crate::own) fn aspect(&self) -> f64 {
        self.viewport_px.0 / self.viewport_px.1.max(1.0)
    }
    /// Shows everything drawn, with a little room; an empty page is shown as it opens.
    pub fn zoom_extents(&mut self) -> Result<()> {
        let extents = self.doc()?.extents();
        let view = if extents.is_empty() { View::default() } else { View::showing(extents, self.aspect(), 1.05) };
        self.state_mut()?.set_view(view);
        Ok(())
    }
    /// Zooms in by `factor` (out below 1) with `about` staying where it is on the screen.
    pub fn zoom_about(&mut self, factor: f64, about: Vec2) -> Result<()> {
        let st = self.state_mut()?;
        let v = st.view();
        let height = (v.height / factor).clamp(1e-9, 1e12);
        if factor.is_finite() && factor > 0.0 {
            st.set_view_quiet(View { center: about + (v.center - about) * (height / v.height), height });
        }
        Ok(())
    }

    /// Opens an empty drawing in front.
    pub fn new_drawing(&mut self) -> usize {
        self.untitled += 1;
        self.open_drawing(Drawing::new_metric(), &format!("Drawing{}", self.untitled), None)
    }
    /// Opens `d` in front, at the view it was saved with, else showing all of it. A command that was asking is cancelled: it
    /// belongs to the drawing it started in.
    pub fn open_drawing(&mut self, d: Drawing, title: &str, path: Option<String>) -> usize {
        self.cancel_running();
        let mut st = DocState::new(d, title, path);
        let extents = st.doc.extents();
        let saved = st.doc.header.saved_view().map(|(center, height)| View { center, height });
        if !saved.is_some_and(|v| st.set_view_quiet(v)) && !extents.is_empty() {
            st.set_view_quiet(View::showing(extents, self.aspect(), 1.1));
        }
        self.docs.push(st);
        self.active = self.docs.len() - 1;
        self.doc_epoch = self.doc_epoch.wrapping_add(1);
        self.active
    }
    /// Brings another drawing to the front. `false`: there is no such drawing.
    pub fn activate(&mut self, index: usize) -> bool {
        let there = index < self.docs.len();
        if there && index != self.active {
            self.cancel_running();
            self.active = index;
            self.doc_epoch = self.doc_epoch.wrapping_add(1);
        }
        there
    }
    /// Closes a drawing without asking. When its owner fails it stays open.
    pub fn close_drawing(&mut self, index: usize) -> Result<()> {
        let uid = self.docs.get(index).ok_or(EngineError::NoDocument)?.uid;
        self.cancel_running();
        owner::closing(self, uid)?;
        // Its owner may have closed others on the way.
        if let Some(index) = self.docs.iter().position(|d| d.uid == uid) {
            self.docs.remove(index);
            self.active = self.active.saturating_sub(usize::from(index < self.active)).min(self.docs.len().saturating_sub(1));
        }
        self.doc_epoch = self.doc_epoch.wrapping_add(1);
        Ok(())
    }

    /// Undoes the last step and gives its name; `None`: there is none. The owner of a drawing keeps its steps.
    pub fn undo(&mut self) -> Result<Option<String>> {
        self.step_back(true)
    }
    /// Does what was undone again.
    pub fn redo(&mut self) -> Result<Option<String>> {
        self.step_back(false)
    }
    fn step_back(&mut self, undo: bool) -> Result<Option<String>> {
        if let Some(done) = owner::history(self, undo) {
            return done;
        }
        let st = self.state_mut()?;
        let Some(step) = (if undo { st.undo.pop() } else { st.redo.pop() }) else { return Ok(None) };
        let back = st.swap(step);
        let label = back.label.clone();
        if undo {
            st.redo.push(back)
        } else {
            st.undo.push(back)
        }
        Ok(Some(label))
    }
}
