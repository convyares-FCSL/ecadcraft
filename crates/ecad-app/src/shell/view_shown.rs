//! Which drawing is on the screen: a page's, a symbol's in the builder, or a title block's. The bottom bar's switches and its
//! zoom, Fit and its key, the View tab and the line that says what a tool asks all ask here, so that they act on what the person
//! sees and never on a page behind it.
//!
//! - [`App::canvas_shown`] is the one answer: the canvas session of the drawing shown. A symbol gives its own
//!   ([`crate::library::builder::Builder::canvas`]), and so does a title block ([`crate::title_blocks::Editor::canvas`]).
//! - One that has no canvas session answers none of them: [`App::drawing_takes`] says why in words, for a greyed switch's hover.
//! - In a list no drawing is on the screen. The View tab is there too, and keeps to the page that is shown next.

use ecad_canvas::view::CadApp;
use ecad_text_macros::tr;
use eframe::egui::Rect;

use crate::library::browser::LibraryTab;
use crate::library::draft::{GRID_MM, fmt_mm};
use crate::library::sides::Side;
use crate::shell::Workspace;
use crate::shell::app::App;
use crate::shell::ribbon::Greyed;

/// A drawing on the screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Drawing {
    Page,
    /// A symbol in the builder, from this side.
    Symbol(Side),
    TitleBlock,
}

/// What is asked of a drawing beside its toggles: to be shown larger, smaller or whole.
pub(crate) const ZOOMS: &str = "zoom";

impl App {
    /// The drawing on the screen; none in a list.
    pub fn drawing_shown(&self) -> Option<Drawing> {
        let state = &self.shell.state;
        if state.workspace.shows_page(state.tab()) {
            return Some(Drawing::Page);
        }
        if let Some(b) = self.symbol_shown() {
            return Some(Drawing::Symbol(b.side));
        }
        (self.title_block_tab_shown() && self.library.tb.draft.is_some()).then_some(Drawing::TitleBlock)
    }

    /// The canvas session of the drawing on the screen, or the page's in a list. None: the drawing shown has none.
    pub fn canvas_shown(&self) -> Option<&CadApp> {
        match self.drawing_shown() {
            None | Some(Drawing::Page) => Some(&self.cad),
            Some(Drawing::Symbol(_)) => self.library.builder.as_ref()?.canvas(),
            Some(Drawing::TitleBlock) => self.library.tb.canvas(),
        }
    }

    /// [`App::canvas_shown`], to change it.
    pub fn canvas_shown_mut(&mut self) -> Option<&mut CadApp> {
        match self.drawing_shown() {
            None | Some(Drawing::Page) => Some(&mut self.cad),
            Some(Drawing::Symbol(_)) => self.library.builder.as_mut()?.canvas_mut(),
            Some(Drawing::TitleBlock) => self.library.tb.canvas_mut(),
        }
    }

    /// Where the drawing on the screen is, when it has a canvas session: on a page under the ribbon and the bars too.
    pub(crate) fn drawing_rect(&self) -> Option<Rect> {
        match self.drawing_shown()? {
            Drawing::Page => self.shell.page_rect,
            _ => self.canvas_shown().and(self.shell.slots.map(|s| s.main)),
        }
    }

    /// Whether the drawing on the screen answers `what`, a toggle's command or [`ZOOMS`]; if not, why.
    pub(crate) fn drawing_takes(&self, what: &str) -> Result<(), Greyed> {
        let drawing = match self.drawing_shown() {
            None | Some(Drawing::Page) => return Ok(()),
            Some(drawing) => drawing,
        };
        if !matches!(what, "grid" | "snap" | "ortho" | ZOOMS) {
            return Err(tr!("shell.shown.only_on_a_page").into());
        }
        if self.canvas_shown().is_some() {
            return Ok(());
        }
        let why: String = match (drawing, what) {
            (Drawing::Symbol(Side::Symbol), "grid") => tr!("shell.shown.symbol_grid", grid = fmt_mm(GRID_MM)),
            (Drawing::Symbol(Side::Symbol), "snap") => tr!("shell.shown.symbol_snap", grid = fmt_mm(GRID_MM)),
            (Drawing::Symbol(Side::Symbol), "ortho") => tr!("shell.shown.symbol_ortho").into(),
            (Drawing::Symbol(Side::Symbol), _) => tr!("shell.shown.symbol_zoom").into(),
            (Drawing::Symbol(_), ZOOMS) => tr!("shell.shown.side_is_whole").into(),
            (Drawing::Symbol(_), _) => tr!("shell.shown.side_is_not_drawn").into(),
            (_, "grid") => tr!("shell.shown.block_grid").into(),
            (_, "snap") => tr!("shell.shown.block_snap").into(),
            (_, "ortho") => tr!("shell.shown.block_ortho").into(),
            _ => tr!("shell.shown.block_zoom").into(),
        };
        Err(why.into())
    }

    /// The symbol builder, while it is what the window shows: open, in Library on its Symbols tab.
    pub fn symbol_shown(&self) -> Option<&crate::library::Builder> {
        let is_here = self.shell.state.workspace == Workspace::Library && self.library_tab() == LibraryTab::Symbols;
        self.library.builder.as_ref().filter(|_| is_here)
    }

    /// Whether the title block editor is what the window shows.
    pub(crate) fn title_block_tab_shown(&self) -> bool {
        self.shell.state.workspace == Workspace::Library && self.library_tab() == LibraryTab::TitleBlocks
    }
}
