//! The canvas: ECAD's painter layer over the page, which the page view draws through
//! its drawing seam. It sets the page view's drawing-area preferences from the
//! tokens (the paper or dark sheet, the selection colour, no grid), then
//! paints what the page view's marks cannot: the sheet's surround and shadow, the 5 mm dot grid, the
//! error and warning markers, the provisional underline, the dashed outlines of a device's other
//! placements on the page, and the companion leader line. Wire colours are drawing content (they
//! print in colour mode), so the page's projection draws them for the sheet the project is shown
//! on (`canvassheet`, kept in the project's display state); a picked dash is swapped for its wire
//! here.
//!
//! # Semantics
//! - Everything painted here is overlay: egui shapes over the page, never entities, so none of it
//!   can reach a plot. The grid alone lies under what is drawn, at the place the page view keeps for it.
//! - **Update map.** What is painted from the project is cached per (project serial, change
//!   count, page, selection, sheet), the key the app already keeps for the Properties section
//!   (`App::seen`'s `props_seen`), and read again only when that key moves: a frame with the same key
//!   reads nothing ([`State::reads`] counts the reads). The grid and the sheet surround are worked
//!   out from the view each frame (no project read). The leader line repaints only while live.
//! - Nothing is painted when the page is not shown (Lists, Library or Publish hiding it,
//!   [`crate::shell::Shell::page_rect`] `None`).
//!
//! Excluded: the inspector's list of related placements (it shows [`related`]'s result), the
//! agent's last write, proposal ghosts.

pub(crate) mod leader;
pub(crate) mod markers;
pub(crate) mod selection;
pub(crate) mod sheet;

use ecad_text_macros::tr;
use std::sync::{Arc, Mutex, PoisonError};

use ecad_canvas::doc::Handle;
use eframe::egui::{self, Rect};
use serde::{Deserialize, Serialize};

pub use selection::{Related, related};

use crate::shell::app::App;

/// The `ui.sheet` command (Text panel ▸ Commands): `ui.sheet paper|follow|dark`, or alone to
/// switch between paper and dark.
pub(crate) const SHEET_COMMAND: &str = "ui.sheet";

/// Which sheet the page is drawn on: a viewing
/// preference of the person, kept with the shell state (eframe storage), never in the project.
/// It changes the screen only: PDFs and prints always use the paper colours.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Sheet {
    /// Always light.
    #[default]
    Paper,
    /// The interface theme: dark in the dark interface, paper in the light one.
    Follow,
    /// Always dark.
    Dark,
}

impl Sheet {
    /// The three choices, in the menu's order.
    pub const ALL: [Sheet; 3] = [Sheet::Paper, Sheet::Follow, Sheet::Dark];

    /// Whether the page is drawn dark in the interface theme in use ([`ecad_widgets::theme`]).
    pub fn is_dark(self) -> bool {
        match self {
            Sheet::Paper => false,
            Sheet::Dark => true,
            Sheet::Follow => ecad_widgets::theme() == ecad_widgets::Theme::Dark,
        }
    }

    /// The sheet's tokens in the interface theme in use.
    pub fn tokens(self) -> &'static ecad_model::palette::Sheet {
        if self.is_dark() { &ecad_model::palette::sheet::DARK } else { &ecad_model::palette::sheet::PAPER }
    }

    pub fn word(self) -> &'static str {
        match self {
            Sheet::Paper => "paper",
            Sheet::Follow => "follow",
            Sheet::Dark => "dark",
        }
    }
}

/// The readable zoom a page first opens at: a tag is this tall, px.
pub const TAG_PX: f64 = 13.0;

/// What the painter keeps between frames (in egui's temporary data, so the app's own state is
/// unchanged).
#[derive(Debug, Default)]
pub struct State {
    key: Option<Key>,
    /// Project reads by the painter layer since start (tests: none while the key is unchanged).
    pub reads: u64,
    /// What the shown page needs painted, from the last read.
    pub page: PageData,
    /// The page last shown and the number of page views stored then (first-open zoom).
    seen_page: Option<ecad_model::PageId>,
    stored_views: usize,
    pub leader: Option<leader::Leader>,
}

/// The cache key: project serial, change count, page, selection, dark sheet, what Show picks out.
type Key = (u64, u64, Option<ecad_model::PageId>, Vec<Handle>, bool, Option<ecad_engine::pointer::shown::Shown>);

/// The page's painted content, in drawing units.
#[derive(Debug, Clone, Default)]
pub struct PageData {
    /// The sheet frames (one per sheet window).
    pub frames: Vec<(ecad_model::Pt, ecad_model::Pt)>,
    pub painted: Vec<ecad_engine::cables::draw::Painted>,
    /// Provisional tag texts: their handles (bounds read from the drawing when painted).
    pub provisional: Vec<Handle>,
    pub related: Related,
    /// What Show picks out on the page.
    pub shown: ecad_engine::pointer::shown::OnPage,
    /// The project's tag height, mm (the first-open zoom).
    pub tag_height: f64,
}

#[derive(Clone, Default)]
struct Slot(Arc<Mutex<State>>);

fn slot(ctx: &egui::Context) -> Arc<Mutex<State>> {
    ctx.data_mut(|d| d.get_temp_mut_or_default::<Slot>(egui::Id::unique("ecad.canvas")).0.clone())
}

/// Run `f` on the painter's state (tests: [`State::reads`], [`State::page`]).
pub fn with_state<R>(ctx: &egui::Context, f: impl FnOnce(&mut State) -> R) -> R {
    let s = slot(ctx);
    let mut g = s.lock().unwrap_or_else(PoisonError::into_inner);
    f(&mut g)
}

/// Apply the canvas preferences and paint the overlay over the page in `page_rect` (`None`: the
/// page is not shown). Called once a frame, right after the page view's drawing.
pub fn paint(t: &mut App, ui: &mut egui::Ui, page_rect: Option<Rect>) {
    apply_preferences(t);
    let ctx = ui.ctx().clone();
    let s = slot(&ctx);
    let mut st = s.lock().unwrap_or_else(PoisonError::into_inner);
    let Some(page_rect) = page_rect else { return };
    if t.shell.page_rect.is_none() {
        return;
    }
    let (Some(rect), Some(xf)) = (t.cad.canvas.rect, t.cad.canvas.xf) else { return };
    let picked = refresh(t, &mut st);
    first_open_zoom(t, &mut st, rect);
    let now = ctx.input(|i| i.time);
    if picked && let Some(companion) = t.shell.slots.and_then(|s| s.companion) {
        st.leader = leader_to_selection(t, &xf, companion, now);
    }
    let sheet = t.shell.state.sheet.tokens();
    let painter = ui.painter_at(rect.intersect(page_rect));
    let grid = t.shell.state.grid.then(|| {
        let d = t.cad.session.drafting_settings();
        let pitch = if d.gridunit.x > 0.0 { d.gridunit.x } else { sheet::GRID_MM };
        sheet::Grid { pitch, lines: t.shell.state.grid_lines, major: d.gridmajor }
    });
    sheet::paint(&painter, &xf, sheet, &st.page.frames, rect, grid, t.cad.canvas.ground);
    t.page_lines.paint(&painter, &xf, sheet);
    markers::paint(&painter, &xf, sheet, t, &st.page);
    if leader::paint(&painter, sheet, &mut st.leader, now) {
        ctx.request_repaint();
    }
}

/// The sheet's colours, the selection colour and the connection points' rings, every frame (cheap assignments). ECAD
/// draws the sheet's grid itself, so the canvas's own stays off.
fn apply_preferences(t: &mut App) {
    let sheet = t.shell.state.sheet;
    let tokens = sheet.tokens();
    t.cad.options.background = Some(ecad_widgets::color(tokens.sheet));
    t.cad.options.selection_color = Some(ecad_widgets::color(tokens.selection));
    // The project is projected in the colours of the sheet it is shown on: tell it, and redraw,
    // on a change. With no page window open there is nothing to redraw; the sheet is kept for the
    // next page shown.
    if let Some(p) = t.project.clone()
        && p.read(&mut t.cad.session, |p, _| *p.display.sheet != *tokens).unwrap_or(false)
        && ecad_engine::commands::call::<ecad_engine::cables::draw::Canvassheet>(
            &mut t.cad.session,
            ecad_engine::cables::draw::CanvassheetParams { dark: sheet.is_dark() },
        )
        .is_err()
    {
        let _ = p.configure(&mut t.cad.session, |p| p.display.sheet = tokens);
    }
    // The connection points' rings follow View ▸ Points (the overlay is drawn each frame).
    let points = t.shell.state.points;
    if let Some(p) = t.project.clone()
        && p.read(&mut t.cad.session, |p, _| p.display.show_points != points).unwrap_or(false)
    {
        let _ = p.configure(&mut t.cad.session, |p| p.display.show_points = points);
    }
    // Wire order and hidden text are the project's own view, and how its T's are drawn its own setting: a command changes them, whoever runs
    // it.
    let project = t.project.clone();
    let angle = |p: &ecad_engine::Project| {
        use ecad_electrical::defaults::wires::{TeeForm, tee_form};
        tee_form(p.ledger.document()) == TeeForm::Angle
    };
    let seen = project.and_then(|p| p.read(&mut t.cad.session, |p, _| (p.display.extras.wire_order, p.display.extras.hidden_text, angle(p))).ok());
    (t.seen.wire_order, t.seen.hidden_text, t.seen.tee_angle) = seen.unwrap_or_default();
    t.cad.session.settings.gridmode = false;
}

/// Read the shown page's painted content again when the cache key moved. Whether only the
/// selection moved, to something (a companion leader line is due).
fn refresh(t: &mut App, st: &mut State) -> bool {
    let Some((serial, count, page, selection)) = t.seen.props_seen.clone() else {
        st.key = None;
        st.page = PageData::default();
        return false;
    };
    let key: Key = (serial, count, page, selection.clone(), t.shell.state.sheet.is_dark(), t.shown_now());
    if st.key.as_ref() == Some(&key) {
        return false;
    }
    let picked = !selection.is_empty() && st.key.as_ref().is_some_and(|k| (k.0, k.1, k.2) == (serial, count, page) && k.3 != selection);
    let Some(p) = t.project.clone() else { return false };
    let Ok(uid) = t.cad.session.state().map(|s| s.uid) else { return false };
    st.reads += 1;
    let read = p.read(&mut t.cad.session, |p, _| {
        let Some(page) = p.page_of(uid) else { return (PageData::default(), None) };
        let doc = p.ledger.document();
        let pick = ecad_engine::cables::draw::pick_routes(p, page, &selection);
        let data = PageData {
            frames: vec![ecad_electrical::pages::generated::sheet_window(doc, page)],
            painted: ecad_engine::cables::draw::painted_marks(p, uid),
            provisional: ecad_engine::cables::draw::provisional_tag_handles(p, page),
            related: related(p, page, &selection),
            shown: ecad_engine::pointer::shown::on_page(p, page),
            tag_height: ecad_drawing_style::text::text_style(doc, ecad_model::look::TextKind::Tag).height,
        };
        (data, pick)
    });
    match read {
        // A dash picked: select its wire instead (the next frame reads again for it).
        Ok((_, Some(routes))) => t.cad.session.set_selection(routes),
        Ok((data, None)) => {
            st.page = data;
            st.key = Some(key);
        }
        Err(_) => {}
    }
    picked
}

/// A leader from the companion's edge to the selected objects on the page, if they show.
fn leader_to_selection(t: &App, xf: &ecad_canvas::view::canvas::Xf, companion: Rect, now: f64) -> Option<leader::Leader> {
    let d = t.cad.session.doc().ok()?;
    let to = t
        .cad
        .session
        .selection()
        .iter()
        .take(selection::MAX_LOOKED_AT)
        .filter_map(|h| d.entity(*h).map(|e| ecad_canvas::doc::extent_bounds(d, e)))
        .map(|b| Rect::from_two_pos(xf.to_screen(b.min), xf.to_screen(b.max)))
        .filter(|r| r.is_finite())
        .reduce(|a, b| a.union(b))?
        .center();
    let x = if to.x < companion.center().x { companion.left() } else { companion.right() };
    let from = egui::pos2(x, to.y.clamp(companion.top(), companion.bottom()));
    Some(leader::Leader { from, to, since: now })
}

/// A page shown for the first time (no view stored for it before this frame) opens with the
/// sheet fitted, frame and title block visible, a 24 px margin, where a tag is [`TAG_PX`] tall; the shell
/// then remembers its zoom per page.
fn first_open_zoom(t: &mut App, st: &mut State, rect: Rect) {
    let page = t.seen.props_seen.as_ref().and_then(|k| k.2);
    let stored: usize = t.shell.views.projects.values().map(|p| p.pages.len()).sum();
    let switched = page != st.seen_page;
    let first = switched && stored == st.stored_views.saturating_add(1);
    st.seen_page = page;
    st.stored_views = stored;
    if !first || rect.height() <= 0.0 {
        return;
    }
    let rect = t.shell.slots.map_or(rect, |s| s.clear_of_ribbon(rect));
    t.fit_sheet_in(rect);
}

/// Give the page view's font table the sheet font (`ecad_engine::install` does it too, and a
/// print). Whether it is registered.
pub fn register_sheet_faces() -> bool {
    ecad_engine::styles::draw::register_sheet_font()
}

/// Whether `line` is the `ui.sheet` command.
pub(crate) fn is_sheet_command(line: &str) -> bool {
    line.split_whitespace().next().is_some_and(|w| w.eq_ignore_ascii_case(SHEET_COMMAND))
}

impl App {
    /// `ui.sheet [paper|dark]`: the sheet the page is drawn on; the reply says which it is now.
    pub fn sheet_command(&mut self, line: &str) {
        let arg = line.split_whitespace().nth(1).map(str::to_ascii_lowercase);
        let sheet = match arg.as_deref() {
            Some("paper" | "light") => Sheet::Paper,
            Some("follow") => Sheet::Follow,
            Some("dark") => Sheet::Dark,
            None if self.shell.state.sheet.is_dark() => Sheet::Paper,
            None => Sheet::Dark,
            Some(other) => {
                self.developer.reply = vec![tr!("canvas.ui_sheet_takes_paper_follow_or", other = format!("{:?}", other))];
                return;
            }
        };
        self.shell.state.sheet = sheet;
        self.developer.reply = vec![tr!("canvas.the_page_is_drawn_on_the", sheet = sheet.word().to_string())];
    }
}
