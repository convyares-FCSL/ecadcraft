//! The bottom bar: one rounded line (36 px) floating 10 px in from the window's edges, over the
//! backdrop and, on a page, over the canvas. Status at the left, the page well in the centre, the
//! view at the right. Every group sits in its own bordered pill.
//!
//! - Status: the save state and time; the revision, "Rev C D*" (opens History); the checks
//!   counter (opens the Checks screen, Release ▸ Checks).
//! - The page well, 880 px, centred: the page shown (number, "/ 09", title) at its centre between
//!   `« ‹` and `› »`, a divider either side; the groups before and the pages before the one shown
//!   left of it, the pages after it, the groups after (folded to a folder, a count and a ›) and +
//!   right of it, so the two sides follow as you move through the book. A page button's
//!   right-click opens the page wheel, as a page row in Book does.
//! - The quick toggles: Grid, Snap, Ortho and Points, lit while on (as View ▸ Display), and Join in line.
//! - The view: standard (its name; opens Settings ▸ Standard) · sheet size · sheet
//!   colour, then Fit, zoom out, zoom % (a click types over it; Enter zooms there), zoom in. − and + go
//!   to the next of the zoom steps (`ZOOM_STEPS`) from wherever the zoom is.
//!
//! Off a page (the table workspaces, Library and Publish) the well and the view groups are hidden; the
//! status stays.
//!
//! **Update map.** The well's groups are rebuilt only when the Pages copy is
//! ([`crate::pages::project_panel::ProjectPanel::rebuilds`]); the revision and sheet text only when the
//! project's change count, the project or the page shown changes. Nothing else is read per frame.

use ecad_text_macros::tr;
use std::collections::BTreeSet;

use ecad_model::{FolderId, PageId};
use ecad_widgets::tokens::{Icon, size, space, ui_type};
use eframe::egui::{self, Rect, pos2, vec2};

use crate::pages::new_page::At;
use crate::shell::app::App;
use crate::shell::theme::Choice;
use crate::shell::view_shown::{Drawing, ZOOMS};
use crate::shell::{Workspace, bar};

/// A pill's glyph, its fold chevron, and a glyph in the sheet menu.
const GLYPH: f32 = 12.0;
const CHEVRON: f32 = 10.0;
const MENU_GLYPH: f32 = 14.0;
/// The colour swatch in the colour pill and the sheet swatch in the sheet menu.
const COLOUR_SWATCH: egui::Vec2 = egui::vec2(12.0, 9.0);
const THEME_SWATCH: egui::Vec2 = vec2(18.0, 14.0);
/// The sheet preview in the sheet card, and a row of the sheet menu.
const SHEET_PREVIEW_H: f32 = 140.0;
const MENU_ROW_H: f32 = 26.0;
/// The tick by the chosen sheet: its points from the tick's centre.
const TICK: [egui::Vec2; 3] = [egui::vec2(-5.0, 0.0), egui::vec2(-1.5, 3.5), egui::vec2(5.0, -4.0)];

/// Accessible labels.
pub const SAVE_STATE: &str = "Save state";
/// What the bar says for a moment (a result with no place of its own), and for how long, s.
const SAID: &str = "ecad.status.said";
const SAID_FOR: f64 = 4.0;
/// The room kept left of the bar's centre for the page shown.
const SAID_CLEAR: f32 = 220.0;
/// The room kept at the bar's right for the switches of a drawing that is no page.
const SWITCHES_CLEAR: f32 = 300.0;

/// Say `words` in the bottom bar for a few seconds, and to a screen reader: a result that has no place of its
/// own on screen (a table copied as CSV).
pub(crate) fn say(ctx: &egui::Context, words: &str) {
    read_out(ctx, words);
    ecad_widgets::live::announce(ctx, words);
}

/// Show `words` there without announcing them: a value that changes with the pointer.
pub(crate) fn read_out(ctx: &egui::Context, words: &str) {
    let now = ctx.input(|i| i.time);
    ctx.data_mut(|d| d.insert_temp(egui::Id::unique(SAID), (words.to_string(), now)));
}

/// The issued revision open read-only (its words are its name), beside Back to current.
pub(crate) const REVISION_OPEN: &str = "ecad.status.revision_open";
/// The standard: opens Settings ▸ Standard.
pub const STANDARD: &str = "Standard: IEC (built in)";
pub(crate) const SHEET_SIZE: &str = "Sheet size";
pub(crate) const FIT: &str = "Fit the sheet";
pub(crate) const ZOOM_IN: &str = "Zoom in";
pub(crate) const ZOOM_OUT: &str = "Zoom out";
pub(crate) const ZOOM: &str = "Zoom";
pub(crate) const PREV_GROUP: &str = "Previous group";
pub const PREV_PAGE: &str = "Previous page";
pub const NEXT_PAGE: &str = "Next page";
pub const NEXT_GROUP: &str = "Next group";
pub const ADD_PAGE: &str = "Add a page after this one";
pub const PAGE_WELL: &str = "Page well";
/// The theme button's stable id.
pub const THEME: &str = "ecad.status.theme";
/// The theme list's width, px.
const THEME_MENU_W: f32 = 260.0;
/// Kept for the Commands button's old callers: the Text panel opens with Ctrl+/.
pub const COMMANDS: &str = "Commands";

/// The pills' height inside the bar.
const PILL_H: f32 = 24.0;
/// A square button in a pill.
const BTN: f32 = 22.0;
/// A page button's width.
const PAGE_BTN: f32 = 32.0;
/// The bottom bar's quick toggles: label, icon and toggle command. The first three are of any drawing, the others of a page.
const QUICK_TOGGLES: [(&str, Icon, &str); 5] = [
    ("Grid", Icon::Grid, "grid"),
    ("Snap", Icon::Snap, "snap"),
    ("Ortho", Icon::Ortho, "ortho"),
    ("Points", Icon::ConnectionPoint, "points"),
    ("Join in line", Icon::Connect, "joininline"),
];

/// The zoom steps of the bottom bar's − and +, in %: from any zoom, the next one out or in.
pub const ZOOM_STEPS: [f64; 16] = [10.0, 25.0, 33.0, 50.0, 67.0, 75.0, 100.0, 125.0, 150.0, 200.0, 300.0, 400.0, 600.0, 800.0, 1200.0, 1600.0];

/// The zoom step after `now` (%): the next larger one with `closer`, else the next smaller; `now` past the last
/// step stays where it is.
pub fn zoom_step(now: f64, closer: bool) -> f64 {
    const SAME: f64 = 0.5;
    let next = if closer { ZOOM_STEPS.iter().find(|z| **z > now + SAME) } else { ZOOM_STEPS.iter().rev().find(|z| **z < now - SAME) };
    next.copied().unwrap_or(now)
}

/// One group of pages in book order (a top-level run of pages sharing a folder).
#[derive(Debug, Clone, PartialEq)]
pub struct WellGroup {
    pub folder: Option<FolderId>,
    pub name: String,
    /// Each page of the Book in the group: the page, which of its sheets (0-based; a report's every sheet is a page of
    /// the Book) and its number.
    pub pages: Vec<(PageId, usize, String)>,
}

/// The well's kept state: its groups (with the Pages copy they were built from) and the groups
/// opened with › in this session.
#[derive(Debug, Clone, Default)]
pub struct Well {
    /// The project and its rebuild of the page rows that the groups are of.
    built_at: Option<(u64, u64)>,
    pub groups: Vec<WellGroup>,
    pub opened: BTreeSet<Option<FolderId>>,
    /// The revision and sheet text, and what they were read at (serial, change count, page).
    facts_at: Option<(u64, u64, Option<PageId>)>,
    /// `("C", true)`: the last issued revision and whether a pending one has changes.
    pub rev: Option<(String, String, bool)>,
    /// The project's devices (the Devices card's summary).
    pub devices: Option<usize>,
    /// The project's own symbols (counted in the Symbol library card's summary).
    pub symbols: usize,
    pub sheet: String,
    /// How many times the groups were rebuilt (tests).
    pub rebuilds: u64,
}

impl App {
    /// Keep the well's groups and facts up to date (see the update map above).
    fn sync_well(&mut self) {
        let built = (self.seen.project_serial, self.panel.rebuilds);
        if self.shell.well.built_at != Some(built) {
            if self.shell.well.built_at.is_some_and(|(project, _)| project != built.0) {
                self.shell.well.opened.clear();
            }
            let mut names = std::collections::BTreeMap::new();
            for r in self.panel.tree() {
                if let ecad_engine::TreeRow::Folder { id, name, .. } = r {
                    names.insert(*id, name.clone());
                }
            }
            let mut groups: Vec<WellGroup> = Vec::new();
            for r in self.panel.rows() {
                let folder = r.folder;
                // A report of several sheets: its first sheet is its row, each later sheet a page after it.
                let later = self.panel.report_sheets(r.id).unwrap_or_default().iter().enumerate().skip(1);
                let pages = std::iter::once((r.id, 0, r.number.clone())).chain(later.map(|(k, n)| (r.id, k, n.clone())));
                match groups.last_mut() {
                    Some(g) if g.folder == folder => g.pages.extend(pages),
                    _ => groups.push(WellGroup {
                        folder,
                        name: folder.and_then(|f| names.get(&f).cloned()).unwrap_or_else(|| tr!("developer.debugger.pages").into()),
                        pages: pages.collect(),
                    }),
                }
            }
            self.shell.well.groups = groups;
            self.shell.well.built_at = Some(built);
            self.shell.well.rebuilds += 1;
        }
        let Some(p) = self.project.clone().filter(|p| p.is_attached(&self.cad.session)) else {
            self.shell.well.facts_at = None;
            self.shell.well.rev = None;
            self.shell.well.symbols = 0;
            return;
        };
        let page = self.panel.active;
        let serial = self.seen.project_serial;
        let now = p.read(&mut self.cad.session, |p, _| p.change_count()).ok();
        let Some(now) = now else { return };
        if self.shell.well.facts_at == Some((serial, now, page)) {
            return;
        }
        let facts = p.read(&mut self.cad.session, |p, _| {
            let doc = p.ledger.document();
            let last = ecad_electrical::releases::revisions::issued(doc).first().map(|r| r.rev().to_string()).unwrap_or_default();
            let pending = ecad_electrical::releases::revisions::pending_rev(doc);
            let dirty = ecad_electrical::releases::revisions::is_pending(&p.ledger);
            let sheet = page.map(|pg| ecad_model::document::sheet::sheet_of(doc, pg)).unwrap_or_else(|| doc.settings().sheet());
            let sheet = sheet.preset_name().map_or_else(|| sheet.size_name(), crate::settings::sheets::size_words);
            ((last, pending, dirty), sheet, doc.devices().len(), ecad_electrical::symbols::project::project_symbols(doc).len())
        });
        if let Ok((rev, sheet, devices, symbols)) = facts {
            self.shell.well.rev = Some(rev);
            self.shell.well.devices = Some(devices);
            self.shell.well.symbols = symbols;
            self.shell.well.sheet = sheet;
            self.shell.well.facts_at = Some((serial, now, page));
        }
    }

    /// Show `page` as a plain page switch (its stored view comes back).
    fn well_show(&mut self, page: PageId, sheet: usize) {
        let shown = if self.panel.sheets().page == Some(page) { self.panel.sheets().shown } else { 0 };
        if self.panel.active == Some(page) && shown == sheet && !self.shell.no_page {
            return;
        }
        if self.panel.active != Some(page) || self.shell.no_page {
            self.shell.restore_view = true;
            let _ = self.pick_page(page);
        }
        // A report's later sheet (or its first, from a later one): that sheet.
        if sheet > 0 || shown > 0 {
            let _ = self.show_sheet(page, sheet);
        }
    }

    /// The group index of the page shown.
    fn well_group_of_active(&self) -> Option<usize> {
        let a = self.panel.active?;
        self.shell.well.groups.iter().position(|g| g.pages.iter().any(|(p, _, _)| *p == a))
    }

    /// The first page of the group before (or after) the shown page's.
    pub fn step_group(&mut self, next: bool) {
        let at = self.well_group_of_active();
        let own = self.own_pages();
        let groups = &self.shell.well.groups;
        let first = |g: &WellGroup| g.pages.iter().map(|(p, _, _)| *p).find(|p| own.as_ref().is_none_or(|own| own.contains(p)));
        let to = match at {
            Some(i) if next => groups.iter().skip(i + 1).find_map(first),
            Some(i) => groups.iter().take(i).rev().find_map(first),
            None => groups.iter().find_map(first),
        };
        if let Some(pg) = to {
            self.well_show(pg, 0);
        }
    }

    /// The zoom of the drawing shown, % (100 % is the paper's size on screen); `None` before it is drawn, or where it can't say.
    pub fn zoom_percent(&self) -> Option<f64> {
        self.canvas_shown()?.canvas.xf.map(|xf| percent_of(xf.scale)).filter(|z| z.is_finite() && *z > 0.0)
    }

    /// Zoom the drawing shown to `percent` about its centre.
    pub fn zoom_to(&mut self, percent: f64) {
        if let Some(now) = self.zoom_percent()
            && percent.is_finite()
            && percent > 0.0
        {
            self.zoom_by(now / percent);
        }
    }

    /// Zoom the drawing shown by `factor` about its centre (> 1 zooms out).
    pub fn zoom_by(&mut self, factor: f64) {
        if let Some(Ok(st)) = self.canvas_shown_mut().map(|c| c.session.state_mut()) {
            let mut v = st.view();
            let h = v.height * factor;
            if h.is_finite() && h > 0.0 {
                v.height = h;
                let _ = st.set_view(v);
            }
        }
    }
}

/// How the open project's work is kept: the status pill's words and dot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SaveState {
    /// No project is open.
    NoProject,
    /// The file is open read-only (why).
    ReadOnly(String),
    /// It is a sample, open to look at only.
    Sample,
    /// The project has no file yet.
    NoFile,
    /// Nobody has changed the new project; its file is made at the first change.
    Unchanged,
    /// Changes are on their way to the file.
    Saving,
    /// A Save As is making the file of this name.
    Copying(String),
    /// The file could not be written (why); the changes are in the journal and it is tried again.
    NotWritten(String),
    /// Everything is in the file.
    Saved,
}

/// What made the project's file match it last: opening it, or a save in this session.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Since {
    Opened,
    Saved,
}

impl SaveState {
    /// The words the pill shows, in the language shown.
    pub fn shown(&self) -> String {
        match self {
            SaveState::NoProject => tr!("shell.status_bar.no_project"),
            SaveState::ReadOnly(_) => tr!("settings.sheets.read_only"),
            SaveState::Sample => tr!("shell.app.sample"),
            SaveState::NoFile | SaveState::Unchanged => tr!("shell.home.no_file_yet"),
            SaveState::Saving => tr!("shell.status_bar.saving"),
            SaveState::Copying(name) => return tr!("shell.status_bar.copying_to_name", name = name.clone()),
            SaveState::NotWritten(_) => tr!("shell.status_bar.not_in_the_file_yet"),
            SaveState::Saved => tr!("developer.debugger.saved"),
        }
        .into()
    }

    /// The whole of it in a sentence or two: what Ctrl+S says and the pill's hover text.
    pub fn sentence(&self) -> String {
        match self {
            SaveState::NoProject => tr!("shell.status_bar.no_project").into(),
            SaveState::Saved | SaveState::Saving => tr!("shell.status_bar.all_changes_are_saved").into(),
            SaveState::ReadOnly(why) => tr!("shell.status_bar.read_only_why", why = why.clone()),
            SaveState::Sample => tr!("shell.app.sample_open_to_look").into(),
            SaveState::NoFile => tr!("shell.status_bar.no_file_yet_kept").into(),
            SaveState::Unchanged => tr!("shell.status_bar.no_file_until_changed").into(),
            SaveState::Copying(name) => tr!("shell.status_bar.copying_to_name_go_on", name = name.clone()),
            SaveState::NotWritten(why) => tr!("shell.status_bar.not_in_the_file_yet_why", why = why.clone()),
        }
    }

    /// Whether Save As is the way on (of a sample, a project made from it): a click on the pill asks for a file.
    pub fn offers_save_as(&self) -> bool {
        matches!(self, SaveState::ReadOnly(_) | SaveState::Sample | SaveState::NoFile | SaveState::Unchanged | SaveState::NotWritten(_))
    }
}

/// A project's name as its file at `path` gives it.
pub(crate) fn name_of(path: &str) -> String {
    std::path::Path::new(path).file_stem().map_or_else(|| path.to_string(), |n| n.to_string_lossy().into_owned())
}

/// Draw the bottom bar in `rect`: one rounded line floating over the backdrop (on a page, over the
/// canvas), in a layer above it.
pub fn show(t: &mut App, ui: &mut egui::Ui, rect: Rect) {
    let area = egui::Area::new(egui::Id::unique("ecad.status_bar.float"))
        .order(egui::Order::Middle)
        .fixed_pos(rect.min)
        .constrain(false)
        .movable(false)
        .interactable(true);
    area.show(&ui.ctx().clone(), |ui| {
        ui.set_clip_rect(rect.expand(SHADOW_ROOM));
        let s = ecad_widgets::SHELL;
        let corner = ecad_widgets::style::corner(ecad_widgets::tokens::radius::TILE);
        ui.painter().add(ecad_widgets::style::shadow().as_shape(rect, corner));
        ui.allocate_rect(rect, egui::Sense::hover());
        ui.painter().rect(
            rect,
            corner,
            ecad_widgets::color(s.panel),
            egui::Stroke::new(ecad_widgets::tokens::line::HAIRLINE_PX, ecad_widgets::color(s.line)),
            egui::StrokeKind::Inside,
        );
        // The grip at the left drags the bar; its groups follow it.
        let grip = Rect::from_min_max(rect.min, pos2(rect.left() + BAR_GRIP_W, rect.bottom()));
        grip_drag(t, ui, grip, rect);
        show_in(t, ui, Rect::from_min_max(pos2(grip.right() - space::S, rect.top()), rect.max));
    });
    // While it is dragged: the dock it would take.
    if let Some(snap) = t.shell.slots.and_then(|s| s.bar_snap) {
        let s = ecad_widgets::SHELL;
        let painter = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Middle, egui::Id::unique("ecad.status_bar.snap")));
        painter.rect(
            snap,
            ecad_widgets::style::corner(ecad_widgets::tokens::radius::TILE),
            ecad_widgets::color(s.accent).gamma_multiply(ecad_widgets::tokens::fade::SOFT),
            egui::Stroke::new(ecad_widgets::tokens::line::EMPHASIS_PX, ecad_widgets::color(s.accent)),
            egui::StrokeKind::Inside,
        );
    }
}

/// The grip's stable id.
pub const GRIP: &str = "ecad.status_bar.grip";

/// The grip's width at the bar's left.
const BAR_GRIP_W: f32 = 22.0;

/// The bar's grip: drag it up or down (it docks at the bottom or under the ribbon, or stays where it
/// is left); Esc puts it back; a double-click sends it home to the bottom. Focused, Up and Down dock it.
fn grip_drag(t: &mut App, ui: &mut egui::Ui, grip: Rect, bar: Rect) {
    let s = ecad_widgets::SHELL;
    let r = ui.interact(grip, egui::Id::unique("ecad.status_bar.grip"), egui::Sense::click_and_drag());
    let label = tr!("shell.status_bar.move");
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
    ecad_widgets::prim::author_id(&r, GRIP);
    let r = r.on_hover_text(format!("{} {}", tr!("shell.status_bar.move_how"), tr!("shell.status_bar.move_keys")));
    let held = r.hovered() || r.dragged();
    let ink = if held { s.text } else { s.line_strong };
    let c = grip.center();
    for (dx, dy) in [(-1.75, -3.5), (-1.75, 0.0), (-1.75, 3.5), (1.75, -3.5), (1.75, 0.0), (1.75, 3.5)] {
        ui.painter().circle_filled(pos2(c.x + dx, c.y + dy), 0.8, ecad_widgets::color(ink));
    }
    let state = &mut t.shell.state;
    // From the keyboard: with the grip focused (Tab), Up docks the bar under the ribbon and Down at the bottom.
    if r.has_focus() {
        let key = |k: egui::Key| ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, k));
        if key(egui::Key::ArrowUp) {
            state.bar_drag = None;
            state.bar_place = crate::shell::cards::BarPlace::Top;
        } else if key(egui::Key::ArrowDown) {
            state.bar_drag = None;
            state.bar_place = crate::shell::cards::BarPlace::Bottom;
        }
    }
    let pointer = r.interact_pointer_pos().or_else(|| ui.ctx().pointer_latest_pos());
    if r.double_clicked() {
        state.bar_drag = None;
        state.bar_place = crate::shell::cards::BarPlace::Bottom;
        return;
    }
    if r.drag_started()
        && let Some(p) = pointer
    {
        state.bar_drag = Some(crate::shell::cards::BarDrag { pointer: p.y, grab: p.y - bar.top() });
    }
    if state.bar_drag.is_some() && crate::shell::keys::escape_pressed(ui.ctx()) {
        state.bar_drag = None;
        return;
    }
    if r.dragged()
        && let (Some(d), Some(p)) = (state.bar_drag.as_mut(), pointer)
    {
        d.pointer = p.y;
        ui.ctx().request_repaint();
    }
    if held {
        ui.ctx().set_cursor_icon(if r.dragged() { egui::CursorIcon::Grabbing } else { egui::CursorIcon::Grab });
    }
    if r.drag_stopped() && state.bar_drag.is_some() {
        if let Some(sl) = t.shell.slots {
            t.shell.state.bar_place = sl.bar_place;
        }
        t.shell.state.bar_drag = None;
    }
}

/// Room round the floating bar for its shadow.
const SHADOW_ROOM: f32 = 24.0;

/// The bar's groups in `rect`.
fn show_in(t: &mut App, ui: &mut egui::Ui, rect: Rect) {
    let s = ecad_widgets::SHELL;
    t.sync_well();
    let y = rect.center().y;
    let pill_at = |x: f32, w: f32| Rect::from_min_size(pos2(x, y - PILL_H / 2.0), vec2(w, PILL_H));
    // Settings shows only the status, as Project, Library and Publish.
    let drawing = t.drawing_shown().filter(|_| !t.shell.settings_open);
    let draw = drawing == Some(Drawing::Page);

    // ---- Status: saved, revision, checks.
    let save = t.save_state();
    let saved_text = match (&save, &t.shell.saved_at) {
        (SaveState::Saved, Some((at, Since::Saved))) => tr!("shell.status_bar.saved_at", at = at.to_string()),
        (SaveState::Saved, Some((at, Since::Opened))) => tr!("shell.status_bar.opened_at", at = at.to_string()),
        _ => save.shown(),
    };
    // Saving is the ordinary state of a moment ago: same dot, same width, so nothing moves while a person works.
    let dot = match save {
        SaveState::Saved | SaveState::Saving | SaveState::Copying(_) => Some(s.ok),
        SaveState::NoProject | SaveState::Unchanged => None,
        SaveState::ReadOnly(_) => Some(s.error),
        SaveState::NotWritten(_) | SaveState::NoFile | SaveState::Sample => Some(s.warning),
    };
    let widest = match (&save, &t.shell.saved_at) {
        (SaveState::Saving | SaveState::Saved, Some((at, _))) => {
            let words = [
                tr!("shell.status_bar.saved_at", at = at.to_string()),
                tr!("shell.status_bar.opened_at", at = at.to_string()),
                SaveState::Saving.shown(),
            ];
            words.iter().map(|w| bar::text_width(ui, w, ui_type::SMALL)).fold(0.0, f32::max)
        }
        _ => bar::text_width(ui, &saved_text, ui_type::SMALL),
    };
    let w = widest + 2.0 * space::M + if dot.is_some() { 12.0 } else { 0.0 };
    let saved = pill_at(rect.left() + space::M, w);
    bar::pill(ui, saved);
    let ways_on = save.offers_save_as();
    let (sense, role) = if ways_on { (egui::Sense::click(), egui::Role::Button) } else { (egui::Sense::hover(), egui::Role::Label) };
    let r = ui.interact(saved, egui::Id::unique(SAVE_STATE), sense);
    r.widget_info(|| egui::WidgetInfo::labeled(role, true, format!("{}: {}", crate::text::label(SAVE_STATE), save.shown())));
    let ask_save_as = r.clicked();
    if save != SaveState::NoProject {
        r.on_hover_text(save.sentence());
    }
    let mut x = saved.left() + space::M;
    if let Some(c) = dot {
        bar::dot(ui, pos2(x + 3.0, y), 3.5, ecad_widgets::color(c));
        x += 12.0;
    }
    bar::text_at(ui, x, y, &saved_text, ui_type::SMALL, ecad_widgets::color(s.text_2));
    let mut x = saved.right() + space::M;

    let mut open_history = false;
    if let Some((last, pending, dirty)) = t.shell.well.rev.clone() {
        let first = if last.is_empty() { tr!("shell.compare.rev").to_string() } else { tr!("shell.compare.rev_last", last = last.to_string()) };
        let star = if dirty { format!(" {pending}*") } else { String::new() };
        let w = size::ICON + space::S + bar::text_width(ui, &first, ui_type::SMALL) + bar::text_width(ui, &star, ui_type::SMALL) + 2.0 * space::M;
        let pill = pill_at(x, w);
        bar::pill(ui, pill);
        let label = tr!(
            "shell.status_bar.pill_first_star",
            pill = crate::text::label(crate::shell::title_bar::REVISION_PILL).to_string(),
            first = first.to_string(),
            star = star.to_string()
        );
        let r = bar::hit(ui, pill.shrink(1.0), &label, false, false, true).on_hover_text(tr!("shell.status_bar.history_revisions_and_changes"));
        open_history = r.clicked();
        let icon = Rect::from_center_size(pos2(pill.left() + space::M + GLYPH / 2.0, y), egui::Vec2::splat(GLYPH));
        ecad_widgets::icons::paint(ui.painter(), icon, Icon::History, ecad_widgets::color(s.text_2));
        let e = bar::text_at(ui, icon.right() + space::S, y, &first, ui_type::SMALL, ecad_widgets::color(s.text_2));
        bar::text_at(ui, e, y, &star, ui_type::SMALL, ecad_widgets::color(s.provisional));
        x = pill.right() + space::M;
    }

    let (n, errors) = t.checks_count();
    let warnings = n.saturating_sub(errors);
    let label = if n == 0 { tr!("inspector.checks_tab.no_problems").to_string() } else { tr!("cables.list.checks").to_string() };
    let counts = [(errors, s.error), (warnings, s.warning)];
    let mut w = bar::text_width(ui, &label, ui_type::SMALL) + 2.0 * space::M;
    for (c, _) in counts.iter().filter(|(c, _)| *c > 0) {
        w += 10.0 + bar::text_width(ui, &c.to_string(), ui_type::SMALL) + space::S;
    }
    let pill = pill_at(x, w);
    bar::pill(ui, pill);
    let r = bar::hit(
        ui,
        pill.shrink(1.0),
        &tr!("shell.status_bar.pill_checks_n", pill = crate::text::label(crate::shell::title_bar::CHECKS_PILL).to_string(), n = n.to_string()),
        false,
        false,
        true,
    )
    .on_hover_text(tr!("shell.status_bar.open_the_checks_tab"));
    let open_checks = r.clicked();
    let mut cx = pill.left() + space::M;
    for (c, tone) in counts.iter().filter(|(c, _)| *c > 0) {
        bar::dot(ui, pos2(cx + 3.0, y), 3.5, ecad_widgets::color(*tone));
        cx = bar::text_at(ui, cx + 10.0, y, &c.to_string(), ui_type::SMALL, ecad_widgets::color(s.text_2)) + space::S;
    }
    bar::text_at(ui, cx, y, &label, ui_type::SMALL, ecad_widgets::color(s.text_2));
    let mut status_right = pill.right();
    // An issued revision open read-only: said in every workspace, with the way back.
    let mut back = false;
    if let Some(words) = t.panel.revision.clone() {
        let x = status_right + space::M;
        let w = bar::text_width(ui, &words, ui_type::SMALL) + 2.0 * space::M + 12.0;
        let open = pill_at(x, w);
        bar::pill(ui, open);
        bar::dot(ui, pos2(open.left() + space::M + 3.0, y), 3.5, ecad_widgets::color(s.warning));
        bar::text_at(ui, open.left() + space::M + 12.0, y, &words, ui_type::SMALL, ecad_widgets::color(s.text));
        ui.interact(open, egui::Id::unique(REVISION_OPEN), egui::Sense::hover())
            .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &words));
        let back_words = crate::text::label(crate::pages::project_panel::BACK_TO_CURRENT);
        let b = pill_at(open.right() + space::S, bar::text_width(ui, back_words, ui_type::SMALL) + 2.0 * space::M);
        bar::pill(ui, b);
        back = bar::hit(ui, b.shrink(1.0), back_words, false, false, true).clicked();
        bar::text_at(ui, b.left() + space::M, y, back_words, ui_type::SMALL, ecad_widgets::color(s.accent_text));
        status_right = b.right();
    }
    if back {
        t.panel_action(crate::pages::project_panel::Action::BackToCurrent);
    }
    // A sample open to look at: the way to a project of one's own, in every workspace.
    if save == SaveState::Sample {
        let words = tr!("shell.app.use_this_sample");
        let b = pill_at(status_right + space::M, bar::text_width(ui, words, ui_type::SMALL) + 2.0 * space::M);
        bar::pill(ui, b);
        if bar::hit(ui, b.shrink(1.0), words, false, false, true).clicked() {
            t.use_open_sample();
        }
        bar::text_at(ui, b.left() + space::M, y, words, ui_type::SMALL, ecad_widgets::color(s.accent_text));
        status_right = b.right();
    }
    // A result said for a moment.
    let now = ui.input(|i| i.time);
    if let Some((words, at)) = ui.ctx().data(|d| d.get_temp::<(String, f64)>(egui::Id::unique(SAID))).filter(|(_, at)| now - at < SAID_FOR) {
        // Long words are cut (the whole is in the tooltip) so the page shown, at the bar's centre, stays clear; with no
        // page in the bar they have the rest of it.
        let x = status_right + space::M;
        let end = match drawing {
            Some(Drawing::Page) => rect.center().x - SAID_CLEAR,
            Some(_) => rect.right() - SWITCHES_CLEAR,
            None => rect.right() - space::M,
        };
        let room = (end - x).max(0.0);
        let line = ecad_widgets::table::cells::fitted(ui, &words, ui_type::SMALL, ecad_widgets::color(s.text_2), room);
        let end = x + line.size().x;
        let top = y - line.size().y / 2.0;
        ui.painter().galley(pos2(x, top), line, ecad_widgets::color(s.text_2));
        let shown = Rect::from_min_max(pos2(status_right + space::M, rect.top()), pos2(end, rect.bottom()));
        ui.interact(shown, egui::Id::unique(SAID).with("shown"), egui::Sense::hover())
            .on_hover_text(&words)
            .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &words));
        ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64((SAID_FOR - (now - at)).max(0.0)));
        status_right = end;
    }

    if ask_save_as {
        t.request_save_as();
    }
    if open_history {
        t.set_workspace(Workspace::Draw);
        t.set_left_tab(crate::shell::LeftTab::History);
    }
    if open_checks {
        t.show_checks();
    }
    t.shell.undoing.passive[1] = None;
    if let Some(drawing) = drawing.filter(|d| *d != Drawing::Page) {
        drawing_switches(t, ui, rect, drawing);
    }
    if !draw {
        return;
    }

    // ---- The view, from the right edge.
    let (zp, zoom_ask) = zoom_pill(ui, rect.right() - space::M, y, t.zoom_percent(), crate::text::label(FIT), &mut t.shell.zoom_edit, None);
    t.shell.undoing.passive[1] = Some(zp);

    let in_use = t.shell.state.theme;
    let theme_word = in_use.name();
    // The standard's name (IEC when built in); its label is `Standard: <name>`.
    let standard = t.standard_words();
    let std_text = standard.trim_start_matches(tr!("inspector.standard")).trim_end_matches(tr!("inspector.built_in")).to_string();
    let std_w = bar::text_width(ui, &std_text, ui_type::SMALL) + 2.0 * space::S;
    let size_text = if t.project_open() { t.shell.well.sheet.clone() } else { "–".to_string() };
    let size_w = bar::text_width(ui, &size_text, ui_type::SMALL) + 2.0 * space::S;
    let col_w = 12.0 + space::XS + bar::text_width(ui, theme_word, ui_type::SMALL) + space::XS + 10.0 + 2.0 * space::S;
    let vw = std_w + size_w + col_w + 2.0 * space::XS;
    let vp = pill_at(zp.left() - space::M - vw, vw);
    bar::pill(ui, vp);
    let mut x = vp.left() + space::XS;
    let std_r = Rect::from_min_size(pos2(x, y - BTN / 2.0), vec2(std_w, BTN));
    let standards = bar::hit(ui, std_r, &standard, false, false, true).on_hover_text(tr!("commands.actions.settings_standards")).clicked();
    ui.painter().text(std_r.center(), egui::Align2::CENTER_CENTER, &std_text, bar::font(ui, ui_type::SMALL), ecad_widgets::color(s.text_2));
    x = std_r.right();
    let size_r = Rect::from_min_size(pos2(x, y - BTN / 2.0), vec2(size_w, BTN));
    let sr = ui.interact(size_r, egui::Id::unique(SHEET_SIZE), egui::Sense::hover());
    sr.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, format!("{}: {size_text}", crate::text::label(SHEET_SIZE))));
    sr.on_hover_text(tr!("shell.status_bar.the_page_s_sheet_page_properties"));
    ui.painter().text(size_r.center(), egui::Align2::CENTER_CENTER, &size_text, bar::font(ui, ui_type::SMALL), ecad_widgets::color(s.text_2));
    x = size_r.right();
    let col_r = Rect::from_min_size(pos2(x, y - BTN / 2.0), vec2(col_w, BTN));
    let auto = t.auto_words();
    let col = bar::hit_with(ui, col_r, egui::Id::unique(THEME), &theme_button(in_use), false, false, true);
    ecad_widgets::prim::author_id(&col, THEME);
    let col = if in_use == Choice::Auto { col.on_hover_text(&auto) } else { col.on_hover_text(tr!("settings.display.theme")) };
    let sw = Rect::from_center_size(pos2(col_r.left() + space::S + COLOUR_SWATCH.x / 2.0, y), COLOUR_SWATCH);
    theme_swatch(ui.painter(), sw, t.shell.state.theme_shown(t.computer_dark));
    let e = bar::text_at(ui, sw.right() + space::XS, y, theme_word, ui_type::SMALL, ecad_widgets::color(s.text_2));
    ecad_widgets::icons::paint(
        ui.painter(),
        Rect::from_center_size(pos2(e + space::XS + CHEVRON / 2.0, y), egui::Vec2::splat(CHEVRON)),
        Icon::ChevronUp,
        ecad_widgets::color(s.text_3),
    );
    let mut pick = None;
    egui::Popup::menu(&col).show(|ui| {
        ui.set_width(THEME_MENU_W);
        ui.label(egui::RichText::new(tr!("settings.display.theme")).small().color(ecad_widgets::color(s.text_3)));
        for choice in Choice::all() {
            let shown = match choice {
                Choice::Auto => t.shell.state.default_theme(t.computer_dark.unwrap_or(false)),
                Choice::One(theme) => theme,
            };
            if theme_choice(ui, choice, shown, choice == in_use).clicked() {
                pick = Some(choice);
            }
            if choice == Choice::Auto {
                ui.add(egui::Label::new(egui::RichText::new(&auto).small().color(ecad_widgets::color(s.text_3))).wrap());
            }
        }
    });

    // ---- The quick toggles, left of the view: Grid, Snap, Ortho, Points and Join in line.
    let (tp, toggled) = toggles_pill(t, ui, vp.left() - space::M, y, &QUICK_TOGGLES);

    // ---- What clicks and windows take, left of the toggles.
    let fw = crate::shell::filter::width(ui, t.shell.filter, BTN) + 2.0 * space::XS;
    let fp = pill_at(tp.left() - space::M - fw, fw);
    bar::pill(ui, fp);
    crate::shell::filter::show(t, ui, Rect::from_center_size(fp.center(), vec2(fw - 2.0 * space::XS, BTN)));

    // ---- The page well, centred, between the status and the filter.
    let ww = size::PAGE_WELL.min((fp.left() - space::M) - (status_right + space::M)).max(0.0);
    let cx = rect.center().x.clamp(status_right + space::M + ww / 2.0, (fp.left() - space::M - ww / 2.0).max(status_right + space::M + ww / 2.0));
    let well = Rect::from_center_size(pos2(cx, y), vec2(ww, PILL_H));
    page_well(t, ui, well);

    if standards {
        t.open_standard(None);
    }
    if let Some(choice) = pick {
        t.shell.state.theme = choice;
    }
    if let Some(c) = toggled {
        t.click_toggle(c);
    }
    t.zoom_asked(zoom_ask);
}

impl App {
    /// Do what was asked in the bottom bar's zoom pill.
    fn zoom_asked(&mut self, ask: Option<ZoomAsk>) {
        match ask {
            Some(ZoomAsk::Fit) => _ = self.fit_sheet(),
            Some(ZoomAsk::To(z)) => self.zoom_to(z),
            None => {}
        }
    }
}

/// The `toggles` in a pill that ends at `right`, each as it is for the drawing shown, grey where that has none; the pill and the
/// one clicked.
fn toggles_pill(t: &App, ui: &mut egui::Ui, right: f32, y: f32, toggles: &[(&'static str, Icon, &'static str)]) -> (Rect, Option<&'static str>) {
    let s = ecad_widgets::SHELL;
    let w = toggles.len() as f32 * BTN + 2.0 * space::XS;
    let pill = Rect::from_min_size(pos2(right - w, y - PILL_H / 2.0), vec2(w, PILL_H));
    bar::pill(ui, pill);
    let mut toggled = None;
    for (i, (label, icon, command)) in toggles.iter().enumerate() {
        let r = Rect::from_min_size(pos2(pill.left() + space::XS + i as f32 * BTN, y - BTN / 2.0), vec2(BTN, BTN));
        let (on, takes) = (t.toggle_on(command), t.drawing_takes(command));
        let name = crate::text::label(label);
        let tip = takes.as_ref().map_or_else(|why| format!("{name}\n{why}"), |()| name.to_string());
        if bar::hit_with(ui, r, egui::Id::unique(("ecad.status.toggle", command)), name, on, false, takes.is_ok()).on_hover_text(tip).clicked() {
            toggled = Some(*command);
        }
        let tone = match takes {
            Err(_) => s.text_3,
            Ok(()) if on => s.accent_text,
            Ok(()) => s.text_2,
        };
        ecad_widgets::icons::paint(ui.painter(), Rect::from_center_size(r.center(), egui::Vec2::splat(GLYPH)), *icon, ecad_widgets::color(tone));
    }
    (pill, toggled)
}

/// What the bar at `rect` has of `drawing`, which is no page: its zoom, and Grid, Snap and Ortho.
fn drawing_switches(t: &mut App, ui: &mut egui::Ui, rect: Rect, drawing: Drawing) {
    let y = rect.center().y;
    let mut right = rect.right() - space::M;
    let mut ask = None;
    let zooms = t.drawing_takes(ZOOMS);
    // A title block that zooms by itself has the zoom over it.
    if drawing != Drawing::TitleBlock || zooms.is_ok() {
        let fit = tr!("shell.status_bar.fit");
        let (pill, asked) = zoom_pill(ui, right, y, t.zoom_percent(), fit, &mut t.shell.zoom_edit, zooms.err().as_ref().map(|why| why.0.as_str()));
        t.shell.undoing.passive[1] = Some(pill);
        right = pill.left() - space::M;
        ask = asked;
    }
    let (_, toggled) = toggles_pill(t, ui, right, y, &QUICK_TOGGLES[..3]);
    if let Some(c) = toggled {
        t.click_toggle(c);
    }
    t.zoom_asked(ask);
}

/// What was asked in a zoom pill.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum ZoomAsk {
    Fit,
    /// This zoom, %.
    To(f64),
}

/// The zoom of a view that shows a millimetre `scale` points long, % (100 % is the paper's size on screen).
pub(crate) fn percent_of(scale: f64) -> f64 {
    scale * 25.4 / 96.0 * 100.0
}

/// The zoom of a view, in a pill that ends at `right`: Fit, −, the % that is typed over, and +. `fit_name`: what Fit is
/// called; `typing`: the % being typed; `why_not`: why it is grey. Returns the pill and what was asked.
pub(crate) fn zoom_pill(
    ui: &mut egui::Ui, right: f32, y: f32, zoom: Option<f64>, fit_name: &str, typing: &mut Option<String>, why_not: Option<&str>,
) -> (Rect, Option<ZoomAsk>) {
    let s = ecad_widgets::SHELL;
    let can = why_not.is_none();
    let ink = ecad_widgets::color(if can { s.text_2 } else { s.text_3 });
    let says = |r: egui::Response| match why_not {
        Some(why) => r.on_hover_text(why),
        None => r,
    };
    let zoom_text = zoom.map_or_else(|| "–".to_string(), |z| format!("{z:.0} %"));
    let fit_w = size::ICON + space::XS + bar::text_width(ui, tr!("shell.status_bar.fit"), ui_type::SMALL) + 2.0 * space::S;
    let zoom_w = bar::text_width(ui, "100 %", ui_type::SMALL) + space::S;
    let w = fit_w + 2.0 * BTN + zoom_w + 2.0 * space::XS;
    let zp = Rect::from_min_size(pos2(right - w, y - PILL_H / 2.0), vec2(w, PILL_H));
    bar::pill(ui, zp);
    let mut x = zp.left() + space::XS;
    let fit_r = Rect::from_min_size(pos2(x, y - BTN / 2.0), vec2(fit_w, BTN));
    let fit = says(bar::hit(ui, fit_r, fit_name, false, false, can)).clicked();
    let icon = Rect::from_center_size(pos2(fit_r.left() + space::S + GLYPH / 2.0, y), egui::Vec2::splat(GLYPH));
    ecad_widgets::icons::paint(ui.painter(), icon, Icon::Fit, ink);
    bar::text_at(ui, icon.right() + space::XS + 2.0, y, tr!("shell.status_bar.fit"), ui_type::SMALL, ink);
    x = fit_r.right();
    let step = |ui: &mut egui::Ui, x: f32, icon, name| {
        says(bar::icon_button(ui, Rect::from_min_size(pos2(x, y - BTN / 2.0), vec2(BTN, BTN)), icon, name, 12.0, can)).clicked()
    };
    let out = step(ui, x, Icon::Minus, crate::text::label(ZOOM_OUT));
    x += BTN;
    let zr = Rect::from_min_size(pos2(x, y - BTN / 2.0), vec2(zoom_w, BTN));
    // The % is typed over: a click opens the box with the number selected; Enter zooms to it, Esc or a click
    // elsewhere leaves it.
    let zoom_id = egui::Id::unique("ecad.status.zoom_typed");
    let mut typed = None;
    if let Some(mut text) = typing.take() {
        let chars = text.chars().count();
        let r = ecad_widgets::control::InPlace::new(&mut text, zoom_id, crate::text::label(ZOOM)).select(chars).show(ui, zr.shrink(1.0));
        if r.lost_focus() {
            if ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                typed = text.trim().trim_end_matches('%').trim().replace(',', ".").parse::<f64>().ok();
            }
            ecad_widgets::control::InPlace::close(ui.ctx(), zoom_id);
        } else {
            *typing = Some(text);
        }
    } else {
        let zl =
            bar::hit_with(ui, zr, egui::Id::unique(ZOOM), &format!("{}: {zoom_text}", crate::text::label(ZOOM)), false, false, can && zoom.is_some());
        let zl = says(zl);
        ui.painter().text(zr.center(), egui::Align2::CENTER_CENTER, &zoom_text, bar::font(ui, ui_type::SMALL), ink);
        if zl.clicked()
            && let Some(z) = zoom
        {
            *typing = Some(format!("{z:.0}"));
        }
    }
    x += zoom_w;
    let zin = step(ui, x, Icon::Plus, crate::text::label(ZOOM_IN));
    let asked = match typed {
        Some(z) => Some(ZoomAsk::To(z)),
        None if fit => Some(ZoomAsk::Fit),
        None => zoom.filter(|_| out || zin).map(|now| ZoomAsk::To(zoom_step(now, zin))),
    };
    (zp, asked)
}

/// One item of the well's page strip.
enum Item {
    /// A page of the Book: the page, which of its sheets, its number.
    Page(PageId, usize, String),
    /// A folded group: its index, name and page count.
    Folded(usize, String, usize),
    /// The open group's folder mark.
    Folder(String),
}

/// The width of the page shown's number, total and title at the well's centre.
const CENTRE_TEXT: f32 = 250.0;

/// The page well in `well`: the page shown, `02 / 09 Motor control`, sits at
/// the well's centre between `« ‹` and `› »`, with a divider either side. Left of it, in book
/// order, the groups before the shown one (folded) and the pages before the one shown, packed
/// towards the divider; right of it the pages after it, the groups after (folded, or opened with
/// ›) and +.
fn page_well(t: &mut App, ui: &mut egui::Ui, well: Rect) {
    if t.shell.waits_behind.is_some_and(|(front, _)| t.panel.active != Some(front)) {
        t.shell.waits_behind = None;
    }
    let s = ecad_widgets::SHELL;
    ui.painter().rect(
        well,
        ecad_widgets::style::corner(ecad_widgets::tokens::radius::BUTTON),
        ecad_widgets::color(s.bg),
        egui::Stroke::new(ecad_widgets::tokens::line::HAIRLINE_PX, ecad_widgets::color(s.line)),
        egui::StrokeKind::Inside,
    );
    let w = ui.interact(well, egui::Id::unique(PAGE_WELL), egui::Sense::hover());
    w.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Group, true, crate::text::label(PAGE_WELL)));
    let y = well.center().y;
    let btn = |x: f32| Rect::from_min_size(pos2(x, y - BTN / 2.0), vec2(BTN, BTN));
    let has_pages = !t.shell.well.groups.is_empty();
    let mut go: Option<(PageId, usize)> = None;
    let mut wheel: Option<(PageId, egui::Pos2)> = None;
    // (group, next)
    let mut step: Option<(bool, bool)> = None;
    let mut open_group = None;
    let mut add = false;

    // The centre: « ‹ [page shown] › », the page text centred on the well.
    let text = Rect::from_center_size(well.center(), vec2(CENTRE_TEXT.min(well.width() / 3.0), BTN));
    let mut x = text.left() - space::XS - 2.0 * BTN;
    let left_div = x - space::S;
    if bar::icon_button(ui, btn(x), Icon::ChevronsLeft, crate::text::label(PREV_GROUP), 12.0, has_pages).clicked() {
        step = Some((true, false));
    }
    x += BTN;
    if bar::icon_button(ui, btn(x), Icon::ChevronLeft, crate::text::label(PREV_PAGE), 12.0, has_pages).clicked() {
        step = Some((false, false));
    }
    let mut x = text.right() + space::XS;
    if bar::icon_button(ui, btn(x), Icon::ChevronRight, crate::text::label(NEXT_PAGE), 12.0, has_pages).clicked() {
        step = Some((false, true));
    }
    x += BTN;
    if bar::icon_button(ui, btn(x), Icon::ChevronsRight, crate::text::label(NEXT_GROUP), 12.0, has_pages).clicked() {
        step = Some((true, true));
    }
    let right_div = x + BTN + space::S;
    bar::vline(ui, left_div, y - 8.0, y + 8.0);
    bar::vline(ui, right_div, y - 8.0, y + 8.0);

    // The page shown: its number, its place among the pages of the book (a report's every sheet is a page) and its
    // title, as one centred line: `402 · 8 of 14  Terminal plan`.
    let (place, total) = book_place(t);
    let active = t.panel.active.filter(|_| !t.shell.no_page).and_then(|a| t.panel.rows().iter().find(|r| r.id == a)).map(|r| {
        let shown = if t.panel.sheets().page == Some(r.id) { t.panel.sheets().shown } else { 0 };
        let number = t.panel.report_sheets(r.id).and_then(|n| n.get(shown)).cloned().unwrap_or_else(|| r.number.clone());
        (number, r.title.clone())
    });
    match &active {
        Some((number, title)) => {
            let number = padded(number);
            let of = tr!("shell.status_bar.place_of_total", place = place.to_string(), total = total.to_string()).to_string();
            let fixed = bar::text_width(ui, &number, ui_type::BODY_EMPHASIS) + space::XS + bar::text_width(ui, &of, ui_type::SMALL) + space::M;
            let title = clip(ui, title, (text.width() - fixed).max(0.0));
            let line = fixed + bar::text_width(ui, &title, ui_type::BODY);
            let x0 = text.center().x - line / 2.0;
            let e = bar::text_at(ui, x0, y, &number, ui_type::BODY_EMPHASIS, ecad_widgets::color(s.text));
            let e = bar::text_at(ui, e + space::XS, y, &of, ui_type::SMALL, ecad_widgets::color(s.text_3));
            bar::text_at(ui, e + space::M, y, &title, ui_type::BODY, ecad_widgets::color(s.text_2));
        }
        None => {
            let words = if t.project_open() { tr!("shell.status_bar.no_page_shown") } else { tr!("shell.status_bar.no_project") };
            ui.painter().text(text.center(), egui::Align2::CENTER_CENTER, words, bar::font(ui, ui_type::SMALL), ecad_widgets::color(s.text_3));
        }
    }

    let shown_sheet = t.panel.active.filter(|a| t.panel.sheets().page == Some(*a)).map_or(0, |_| t.panel.sheets().shown);
    let (left, right) = well_sides(&t.shell.well, t.well_group_of_active(), t.panel.active.map(|a| (a, shown_sheet)));
    // Left: what fits nearest the page shown, packed towards the divider.
    let room_l = (left_div - space::S) - (well.left() + space::S);
    let (lo, hi, used) = window(&left, left.len(), room_l);
    let mut x = left_div - space::S - used;
    for i in left.get(lo..hi).unwrap_or_default() {
        draw_item(t, ui, i, x, y, &mut go, &mut wheel, &mut open_group);
        x += item_w(i);
    }
    // Right: the first items that fit, then +.
    let plus = t.project_open();
    let room_r = (well.right() - space::S) - (right_div + space::S) - if plus { BTN + space::XS } else { 0.0 };
    let (_, hi, _) = window(&right, 0, room_r);
    let mut x = right_div + space::S;
    for i in right.get(..hi).unwrap_or_default() {
        draw_item(t, ui, i, x, y, &mut go, &mut wheel, &mut open_group);
        x += item_w(i);
    }
    if plus && bar::icon_button(ui, btn(x + space::XS), Icon::Plus, crate::text::label(ADD_PAGE), 12.0, true).clicked() {
        add = true;
    }

    if let Some((p, k)) = go {
        t.well_show(p, k);
    }
    if let Some((p, at)) = wheel {
        // The same wheel a page row in Book gets (the page row's slots).
        t.open_page_wheel(p, at);
    }
    match step {
        Some((true, next)) => t.step_group(next),
        Some((false, next)) => t.step_page(next),
        None => {}
    }
    if let Some(gi) = open_group
        && let Some(g) = t.shell.well.groups.get(gi)
    {
        let folder = g.folder;
        t.shell.well.opened.insert(folder);
    }
    if add {
        let folder = t.panel.target_folder();
        t.open_new_page(t.new_page_goes_after().map_or(At::Folder(folder), At::After));
    }
}

/// The items either side of the page shown, in book order: the pages before it (and the groups
/// before its group) on the left, the pages after it (and the groups after) on the right. The page
/// shown is at the centre, so it is on neither side; with no page shown everything is on the left.
fn well_sides(well: &Well, at: Option<usize>, active: Option<(PageId, usize)>) -> (Vec<Item>, Vec<Item>) {
    let several = well.groups.len() > 1;
    let (mut left, mut right) = (Vec::new(), Vec::new());
    for (gi, g) in well.groups.iter().enumerate() {
        let open = Some(gi) == at || well.opened.contains(&g.folder) || !several;
        let side = if at.is_some_and(|a| gi > a) { &mut right } else { &mut left };
        if !open {
            side.push(Item::Folded(gi, g.name.clone(), g.pages.len()));
            continue;
        }
        if g.folder.is_some() || several {
            side.push(Item::Folder(g.name.clone()));
        }
        let shown = g.pages.iter().position(|(p, k, _)| Some((*p, *k)) == active);
        for (i, (p, k, n)) in g.pages.iter().enumerate() {
            match shown {
                Some(s) if i == s => {}
                Some(s) if i > s => right.push(Item::Page(*p, *k, n.clone())),
                _ => left.push(Item::Page(*p, *k, n.clone())),
            }
        }
    }
    (left, right)
}

/// An item's width in the well.
fn item_w(i: &Item) -> f32 {
    match i {
        Item::Page(..) => PAGE_BTN + space::XXS,
        Item::Folder(_) => 24.0,
        // A folded group's chip, then a gap.
        Item::Folded(_, _, n) => 44.0 + 7.0 * n.to_string().len() as f32 + space::M,
    }
}

/// The run of `items` that fits in `room`, grown from `around` both ways: `(lo, hi, width)`.
fn window(items: &[Item], around: usize, room: f32) -> (usize, usize, f32) {
    let (mut lo, mut hi) = (around.min(items.len()), around.min(items.len()));
    let mut used = 0.0;
    loop {
        let mut grew = false;
        if let Some(i) = items.get(hi)
            && used + item_w(i) <= room
        {
            used += item_w(i);
            hi += 1;
            grew = true;
        }
        if lo > 0
            && let Some(i) = items.get(lo - 1)
            && used + item_w(i) <= room
        {
            used += item_w(i);
            lo -= 1;
            grew = true;
        }
        if !grew {
            return (lo, hi, used);
        }
    }
}

/// Draw one well item at `x`; a click on a page shows it, a right-click opens its wheel, a click on
/// a folded group opens it.
#[allow(clippy::too_many_arguments)]
fn draw_item(
    t: &App, ui: &mut egui::Ui, i: &Item, x: f32, y: f32, go: &mut Option<(PageId, usize)>, wheel: &mut Option<(PageId, egui::Pos2)>,
    open_group: &mut Option<usize>,
) {
    let s = ecad_widgets::SHELL;
    match i {
        Item::Folder(name) => {
            let r = Rect::from_center_size(pos2(x + MENU_GLYPH / 2.0 + 3.0, y), egui::Vec2::splat(MENU_GLYPH));
            ecad_widgets::icons::paint(ui.painter(), r, Icon::Folder, ecad_widgets::color(s.text_3));
            ui.interact(r, egui::Id::unique(("ecad.well.folder", name)), egui::Sense::hover()).on_hover_text(name);
        }
        Item::Page(p, k, n) => {
            let r = Rect::from_min_size(pos2(x, y - BTN / 2.0), vec2(PAGE_BTN, BTN));
            // The page shown sits at the centre, so no button here is the shown one.
            let id = egui::Id::unique(("ecad.well.page", p, k));
            let resp = bar::text_button_small(ui, r, id, &padded(n), &tr!("shell.status_bar.page_n", n = n.to_string()), false);
            if resp.hovered() {
                hover_preview(t, ui, r, *p, n);
            }
            if resp.clicked() {
                *go = Some((*p, *k));
            }
            if resp.secondary_clicked() {
                *wheel = Some((*p, resp.interact_pointer_pos().unwrap_or(r.center())));
            }
        }
        Item::Folded(gi, name, count) => {
            let r = Rect::from_min_size(pos2(x + space::XS, y - BTN / 2.0), vec2(item_w(i) - space::M, BTN));
            ui.painter().rect_stroke(
                r,
                ecad_widgets::tokens::radius::FIELD,
                egui::Stroke::new(ecad_widgets::tokens::line::HAIRLINE_PX, ecad_widgets::color(s.line)),
                egui::StrokeKind::Inside,
            );
            let resp = bar::hit(ui, r, &tr!("shell.status_bar.group_name", name = name.to_string()), false, false, true).on_hover_text(name);
            let icon = Rect::from_center_size(pos2(r.left() + ecad_widgets::tokens::space::L, y), egui::Vec2::splat(GLYPH));
            ecad_widgets::icons::paint(ui.painter(), icon, Icon::Folder, ecad_widgets::color(s.text_3));
            let e = bar::text_at(ui, icon.right() + space::XS, y, &count.to_string(), ui_type::SMALL, ecad_widgets::color(s.text_2));
            ecad_widgets::icons::paint(
                ui.painter(),
                Rect::from_center_size(pos2(e + ecad_widgets::tokens::space::S, y), egui::Vec2::splat(ecad_widgets::tokens::space::M)),
                Icon::ChevronRight,
                ecad_widgets::color(s.text_3),
            );
            if resp.clicked() {
                *open_group = Some(*gi);
            }
        }
    }
}

/// The preview above a hovered page button: a sketch of the page, its
/// number and title, its group and "click to go". The sketch is the panels' drawn thumbnail, not
/// a render of the page.
fn hover_preview(t: &App, ui: &egui::Ui, button: Rect, page: PageId, number: &str) {
    let s = ecad_widgets::SHELL;
    let title = t.panel.rows().iter().find(|r| r.id == page).map(|r| r.title.clone()).unwrap_or_default();
    let group = t.shell.well.groups.iter().find(|g| g.pages.iter().any(|(p, _, _)| *p == page)).map(|g| g.name.clone()).unwrap_or_default();
    let size = vec2(PREVIEW_W, PREVIEW_H);
    let at = pos2(button.center().x - size.x / 2.0, button.top() - space::S - size.y);
    egui::Area::new(egui::Id::unique("ecad.well.preview")).order(egui::Order::Tooltip).fixed_pos(at).interactable(false).show(ui.ctx(), |ui| {
        let card = Rect::from_min_size(at, size);
        ui.painter().add(ecad_widgets::style::shadow().as_shape(card, 6.0));
        ui.painter().rect(
            card,
            6.0,
            ecad_widgets::color(s.bg),
            egui::Stroke::new(ecad_widgets::tokens::line::HAIRLINE_PX, ecad_widgets::color(s.line_strong)),
            egui::StrokeKind::Inside,
        );
        let sheet = Rect::from_min_size(card.min + vec2(space::S, space::S), vec2(size.x - 2.0 * space::S, SHEET_PREVIEW_H));
        crate::shell::glyphs::preview(ui.painter(), sheet, ecad_widgets::color(s.page.sheet), ecad_widgets::color(s.page.ink_2));
        let y = sheet.bottom() + 16.0;
        let x = card.left() + space::M;
        let e = bar::text_at(ui, x, y, &padded(number), ui_type::BODY_EMPHASIS, ecad_widgets::color(s.text));
        let room = card.right() - e - space::L;
        bar::text_at(ui, e + space::S, y, &clip(ui, &title, room), ui_type::BODY, ecad_widgets::color(s.text));
        let line = if group.is_empty() {
            tr!("shell.status_bar.click_to_go").to_string()
        } else {
            tr!("shell.status_bar.group_group_click_to_go", group = group.to_string())
        };
        bar::text_at(ui, x, y + 20.0, &line, ui_type::SMALL, ecad_widgets::color(s.text_2));
        ui.allocate_rect(card, egui::Sense::hover());
    });
}

/// The hover preview's size.
const PREVIEW_W: f32 = 228.0;
const PREVIEW_H: f32 = 198.0;

/// A page number as the well shows it: a plain number padded to two digits (`2` → `02`), any
/// other number as it is.
fn padded(number: &str) -> String {
    if number.len() < 2 && ecad_model::naming::words::is_digits(number) { format!("{number:0>2}") } else { number.to_string() }
}

/// `text` cut to `room` px with an ellipsis.
fn clip(ui: &egui::Ui, text: &str, room: f32) -> String {
    if bar::text_width(ui, text, ui_type::BODY) <= room {
        return text.to_string();
    }
    let mut out = String::new();
    for c in text.chars() {
        out.push(c);
        if bar::text_width(ui, &format!("{out}…"), ui_type::BODY) > room {
            out.pop();
            break;
        }
    }
    format!("{out}…")
}

impl App {
    /// `Standard: <name>`, or [`STANDARD`] with IEC (built in) or no project. One
    /// field read, no copy of the project.
    pub fn standard_words(&mut self) -> String {
        let name = self.project.clone().and_then(|p| {
            p.read(&mut self.cad.session, |p, _| p.ledger.document().company_library().map(|(_, l)| l.name.to_string())).ok().flatten()
        });
        name.map_or_else(|| crate::text::label(STANDARD).to_string(), |n| tr!("shell.status_bar.standard_n", n = n.to_string()))
    }

    /// How the open project's work is kept.
    pub fn save_state(&mut self) -> SaveState {
        use ecad_engine::Saving as S;
        let state = match self.status() {
            None => SaveState::NoProject,
            Some(st) if st.sample => SaveState::Sample,
            Some(st) => match st.saving {
                S::Saved => SaveState::Saved,
                S::Writing => SaveState::Saving,
                S::Copying(path) => SaveState::Copying(name_of(&path)),
                S::NotWritten(why) => SaveState::NotWritten(why),
                S::ReadOnly => SaveState::ReadOnly(st.file.read_only.unwrap_or_default()),
                S::NoFile => SaveState::NoFile,
                S::Unchanged => SaveState::Unchanged,
            },
        };
        // The time it became saved (this session; local time from the host), and how: a project
        // just opened (or another one) is "Opened", never "Saved", until it is saved.
        let serial = self.seen.project_serial;
        let was = self.shell.saved_was.take().filter(|(_, s)| *s == serial).map(|(st, _)| st);
        if state == SaveState::Saved && was != Some(SaveState::Saved) {
            let since = if was.is_none() { Since::Opened } else { Since::Saved };
            let h = crate::shell::host::host();
            self.shell.saved_at = Some(((h.local_time)((h.now_ms)(), false), since));
        }
        self.shell.saved_was = Some((state.clone(), serial));
        state
    }

    /// The sheet zone (column and row labels) under the pointer on the page shown, if any.
    pub fn zone_under_cursor(&mut self, ctx: &egui::Context) -> Option<String> {
        let at = ctx.pointer_hover_pos().filter(|at| self.over_shown_page(ctx, *at))?;
        let xf = self.cad.canvas.xf?;
        let w = xf.to_world(at);
        let p = self.project.clone()?;
        let page = self.panel.active?;
        p.read(&mut self.cad.session, |p, _| {
            let grid = ecad_model::document::sheet::Grid::of(p.ledger.document(), page);
            let (c, r) = (grid.column_of(w.x)?, grid.row_of(w.y)?);
            Some(ecad_model::connectivity::derive::zone_text(&grid.column_label(c), &grid.row_label(r)))
        })
        .ok()
        .flatten()
    }

    /// Open or close the Text panel (Ctrl+/), its field taking the keyboard.
    pub fn toggle_text_panel(&mut self) {
        self.shell.state.text_panel = !self.shell.state.text_panel;
        self.developer.open = self.shell.state.text_panel;
        if self.shell.state.text_panel {
            // It opens over the Device card.
            self.set_card_on(crate::shell::cards::Card::Device, true);
            self.command.focus = true;
        }
    }
}

/// The theme button's accessible name when `choice` is in use: `Theme: Dark`.
pub fn theme_button(choice: Choice) -> String {
    tr!("shell.theme.button", name = choice.name().to_string())
}

/// A theme's small swatch: its window round its page.
fn theme_swatch(painter: &egui::Painter, r: Rect, theme: ecad_widgets::Theme) {
    let of = theme.shell();
    painter.rect(
        r,
        SWATCH_CORNER,
        ecad_widgets::color(of.panel),
        egui::Stroke::new(ecad_widgets::tokens::line::HAIRLINE_PX, ecad_widgets::color(ecad_widgets::SHELL.line_strong)),
        egui::StrokeKind::Inside,
    );
    painter.rect_filled(r.shrink(SWATCH_EDGE), 0.0, ecad_widgets::color(of.page.sheet));
}

/// The corners of a theme's swatch, and how much of its window shows round its page, px.
const SWATCH_CORNER: f32 = 1.5;
const SWATCH_EDGE: f32 = 3.0;

/// One row of the theme list: `theme`'s swatch, the choice's name, and a tick when it is in use. Its accessible label is the
/// name alone.
fn theme_choice(ui: &mut egui::Ui, choice: Choice, theme: ecad_widgets::Theme, chosen: bool) -> egui::Response {
    let s = ecad_widgets::SHELL;
    let (r, resp) = ui.allocate_exact_size(vec2(THEME_MENU_W, MENU_ROW_H), egui::Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, chosen, choice.name()));
    ecad_widgets::prim::author_id(&resp, &format!("{THEME}.{}", choice.word()));
    if chosen || resp.hovered() {
        let fill = if chosen { s.accent_soft } else { s.hover };
        ui.painter().rect_filled(r, ecad_widgets::style::corner(ecad_widgets::tokens::radius::BUTTON), ecad_widgets::color(fill));
    }
    let y = r.center().y;
    let swatch = Rect::from_center_size(pos2(r.left() + space::S + THEME_SWATCH.x / 2.0, y), THEME_SWATCH);
    theme_swatch(ui.painter(), swatch, theme);
    bar::text_at(ui, swatch.right() + space::S, y, choice.name(), ui_type::BODY, ecad_widgets::color(s.text));
    if chosen {
        let c = pos2(r.right() - space::S - 6.0, y);
        let tick = TICK.iter().map(|d| c + *d).collect::<Vec<_>>();
        ui.painter().add(egui::Shape::line(tick, egui::Stroke::new(ecad_widgets::tokens::line::ICON_STROKE_PX, ecad_widgets::color(s.accent_text))));
    }
    resp
}

impl App {
    /// The place (1-based) of the page shown among the pages of the book, and how many there are: a report's every
    /// sheet is a page of its own (the page bar's `8 of 14`). `(0, total)` with no page shown.
    #[must_use]
    pub fn book_place(&self) -> (usize, usize) {
        book_place(self)
    }
}

fn book_place(t: &App) -> (usize, usize) {
    let mut place = 0;
    let mut total = 0;
    for r in t.panel.rows() {
        let n = t.panel.report_sheets(r.id).map_or(1, <[String]>::len);
        if t.panel.active == Some(r.id) {
            let shown = if t.panel.sheets().page == Some(r.id) { t.panel.sheets().shown } else { 0 };
            place = total + shown.min(n.saturating_sub(1)) + 1;
        }
        total += n;
    }
    (place, total)
}
