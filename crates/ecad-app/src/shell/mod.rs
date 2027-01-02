//! The shell: ECAD's window around the page. One bar at each edge; the drawing comes first.
//!
//! - the title bar: ECAD, Home, File, save, undo, redo, `project › page`, the agent icon, Settings,
//!   help, the version and the window's buttons ([`title_bar`]);
//! - the ribbon under it: the workspace tile and its switcher (ten workspaces, Ctrl+1 to Ctrl+9 and Ctrl+0),
//!   the workspace's tabs with Search commands (Ctrl+Space) at the right, and the tools in captioned
//!   groups ([`ribbon`]); the tool groups' state (last-used tools, the wheel, the intent line) is
//!   kept in [`tool_strip`];
//! - the panel slot at the left while a panel is open on a page: Book, Devices or History,
//!   navigation only ([`left`]);
//! - main view: the page (drawn by the page view)
//!   in Draw and in Panels' layout, or a table workspace, Library and Publish hosting today's
//!   tables, symbol search and Release / Print Book; it splits for a companion view ([`mod@layout`]).
//!   The page decides the workspace: a panel layout page shows in Panels ▸ 2D Layout, any other page in
//!   Draw;
//! - the eight floating cards ([`cards`]): Browser, Devices, Symbol library and History, and the four about what is
//!   selected ([`crate::inspector`]), with the Text panel over Device (Ctrl+/; [`text_panel`]); the Agent panel ([`crate::agent::panel`])
//!   opens in the Properties card while agent access is on or a finished session's record is kept, drawn
//!   over Library's and Publish's right column there;
//! - the bottom bar: status, the page well and the view ([`status_bar`]);
//! - the review drawer under the canvas, only while a symbol review or Compare shows
//!   ([`drawer`]);
//! - Settings, a full-window overlay opened from the project menu ([`crate::settings`]).
//!
//! Panels keep their contents; only their framing is the shell's. The shell's state
//! and the per-project page views persist in eframe's storage ([`state`]).

pub mod app;
pub(crate) mod arrow_tiles;
pub(crate) mod bar;
pub mod box_card;
pub mod brand;
pub mod cable_card;
pub mod cards;
pub(crate) mod clicks;
pub mod compare;
pub mod conflicts;
pub mod connector;
pub mod copies;
pub(crate) mod dialogs;
pub(crate) mod drawer;
pub(crate) mod empty;
pub(crate) mod file_versions;
pub(crate) mod files;
pub mod filter;
pub(crate) mod glyphs;
pub(crate) mod help;
pub mod home;
pub mod host;
pub(crate) mod hover;
pub mod intent;
pub mod keymap;
pub(crate) mod keys;
pub mod layout;
pub mod left;
pub mod making;
pub mod mark;
pub(crate) mod name_box;
pub mod pick;
pub mod placing;
pub mod plc_card;
pub mod recents;
pub mod reference_card;
pub mod report_problem;
pub mod ribbon;
pub mod runtime;
pub mod single_line_card;
pub(crate) mod spacing;
pub mod state;
pub mod status_bar;
pub mod sure;
pub mod symbol_library;
pub mod table_editor;
pub mod terminal_card;
pub(crate) mod text_panel;
pub mod theme;
pub mod title_bar;
pub mod toggles;
pub mod tool_card;
pub mod tool_strip;
pub(crate) mod undoing;
pub mod view_shown;
pub mod web;
pub mod whats_new;
pub(crate) mod wheel;
pub mod window_edges;
pub mod wire_card;
pub mod wire_given;
pub mod wire_set;

use ecad_text_macros::tr;
use std::collections::BTreeSet;

use ecad_model::PageId;
use eframe::egui::{self, Rect};

use crate::shell::app::App;
pub use files::OpenProjectError;
pub use layout::{Slots, layout};
pub use state::{LeftTab, ShellState, Tab, Views, Workspace, WorkspaceGroup};

/// The margin round the sheet when it fits the canvas, px.
pub const FIT_MARGIN: f32 = 24.0;

/// Accessible labels of the shell's own elements (tests find them by label).
pub const SETTINGS: &str = "Settings";
/// The Agent panel's shell command (`on`, `off`, alone to flip, or `{"show": seq}`).
pub(crate) const AGENT_PANEL_COMMAND: &str = "ui.agentpanel";

/// One place visited, for Back and Forward (Alt+Left, Alt+Right).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Visit {
    pub workspace: Workspace,
    pub page: Option<PageId>,
}

/// The tables the data workspaces show ([`ListsView::home`]): Devices, Terminals, PLC, Wiring,
/// Calculations, Release ▸ Checks and Release ▸ Reports. While a workspace shows a view the left panel or the
/// drawer also hosts, that one defers to it (one table is drawn once a frame).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ListsView {
    #[default]
    Devices,
    TerminalBlocks,
    /// Terminals ▸ Terminal list.
    TerminalList,
    /// Project ▸ PLC (the nodes, their slots and a slot's channels).
    Plc,
    /// PLC ▸ I/O list.
    IoList,
    Wires,
    Cables,
    /// Wiring ▸ Connectors.
    Connectors,
    /// Project ▸ Power (Current and Heat).
    Power,
    Checks,
    /// Devices ▸ Parts list.
    Reports,
    /// Devices ▸ Purchase list.
    PurchaseList,
}

impl ListsView {
    /// The tabs of the Project workspace strip (the Checks screen is Release's).
    pub const ALL: [ListsView; 11] = crate::workspace::frame::TABS;

    /// The workspace and tab that show it.
    pub fn home(self) -> (Workspace, Tab) {
        match self {
            ListsView::Devices => (Workspace::Devices, Tab::Devices),
            ListsView::Checks => (Workspace::Release, Tab::Checks),
            ListsView::TerminalBlocks => (Workspace::Terminals, Tab::Strips),
            ListsView::Connectors => (Workspace::Wiring, Tab::Connectors),
            ListsView::TerminalList => (Workspace::Terminals, Tab::TerminalList),
            ListsView::IoList => (Workspace::Plc, Tab::IoList),
            ListsView::Plc => (Workspace::Plc, Tab::Cards),
            ListsView::Wires => (Workspace::Wiring, Tab::Wires),
            ListsView::Cables => (Workspace::Wiring, Tab::Cables),
            ListsView::Power => (Workspace::Calculations, Tab::Power),
            ListsView::Reports => (Workspace::Devices, Tab::PartsList),
            ListsView::PurchaseList => (Workspace::Devices, Tab::PurchaseList),
        }
    }

    /// Whether it is one of the two lists of parts.
    pub(crate) fn lists_parts(self) -> bool {
        matches!(self, ListsView::Reports | ListsView::PurchaseList)
    }

    /// The table a workspace's tab shows, if it shows one of these.
    pub fn of(w: Workspace, tab: Tab) -> Option<ListsView> {
        Some(match (w, tab) {
            (Workspace::Devices, Tab::Devices) => ListsView::Devices,
            (Workspace::Terminals, Tab::Strips) => ListsView::TerminalBlocks,
            (Workspace::Wiring, Tab::Connectors) => ListsView::Connectors,
            (Workspace::Terminals, Tab::TerminalList) => ListsView::TerminalList,
            (Workspace::Plc, Tab::IoList) => ListsView::IoList,
            // Network is PLC's second view of the same nodes.
            (Workspace::Plc, Tab::Cards | Tab::Network) => ListsView::Plc,
            (Workspace::Wiring, Tab::Wires) => ListsView::Wires,
            (Workspace::Wiring, Tab::Cables) => ListsView::Cables,
            (Workspace::Calculations, Tab::Power | Tab::Heat) => ListsView::Power,
            // The two lists of parts: one row per part, with how many.
            (Workspace::Devices, Tab::PartsList) => ListsView::Reports,
            (Workspace::Devices, Tab::PurchaseList) => ListsView::PurchaseList,
            // The project's checks: a screen of their own beside Output and Revisions.
            (Workspace::Release, Tab::Checks) => ListsView::Checks,
            _ => return None,
        })
    }

    /// Its name in the Project workspace's tab strip.
    pub fn label(self) -> &'static str {
        match self {
            ListsView::Devices => crate::text::label(LISTS_DEVICES),
            ListsView::TerminalBlocks => crate::text::label(LISTS_TERMINAL_STRIPS),
            ListsView::Connectors => tr!("library.browser.connectors"),
            ListsView::TerminalList => tr!("printed.terminal_list"),
            ListsView::IoList => tr!("generated.io_list"),
            ListsView::Plc => LISTS_PLC,
            ListsView::Wires => crate::text::label(LISTS_WIRES),
            ListsView::Cables => crate::text::label(LISTS_CABLES),
            ListsView::Power => crate::text::label(LISTS_POWER),
            ListsView::Checks => crate::text::label(LISTS_CHECKS),
            ListsView::Reports => tr!("reports.list.parts_list"),
            ListsView::PurchaseList => tr!("reports.list.purchase_list"),
        }
    }
}

pub(crate) const LISTS_DEVICES: &str = "Devices";
pub const LISTS_TERMINAL_STRIPS: &str = "Terminals";
/// The node overview and the I/O list.
pub(crate) const LISTS_PLC: &str = "PLC";
pub(crate) const LISTS_WIRES: &str = "Wires";
pub(crate) const LISTS_CABLES: &str = "Cables";
pub(crate) const LISTS_POWER: &str = "Power";
pub(crate) const LISTS_CHECKS: &str = "Check list";
/// Said in the left panel's Devices tab while Lists shows the same view.
pub(crate) const DEVICES_IN_LISTS: &str = "The devices are shown in Project ▸ Devices.";

/// Release's two hosted bodies: Revisions and Publish.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ReleaseTab {
    #[default]
    Revisions,
    Publish,
}

/// Build counters of the hosted views (a commit changing nothing a view shows leaves
/// its counter unchanged).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Counters {
    /// How many times the changed-elsewhere dots were worked out from the change feed.
    pub dots: u64,
}

/// The shell's state in the app.
pub struct Shell {
    pub state: ShellState,
    pub views: Views,
    /// The start page.
    pub home: home::Home,
    /// Whether Cables' panels have taken their stored order and folds this run.
    pub(crate) cables_arranged: bool,
    /// The texts last written to storage, so `save` writes only when something changed.
    stored: (String, String),
    /// Lines to put in the command history once the window runs (an unreadable stored value).
    pub notes: Vec<String>,
    /// The slots of the last frame.
    pub slots: Option<Slots>,
    /// The project change count and serial the dots were worked out at.
    seen: Option<(u64, u64)>,
    pub counters: Counters,
    /// Back and forward over page and workspace visits.
    pub back: Vec<Visit>,
    pub forward: Vec<Visit>,
    last_visit: Option<Visit>,
    pub tools: tool_strip::ToolStrip,
    /// The Cable slash tool's cable picker.
    pub slash_picker: crate::inspector::slash_picker::Picker,
    pub settings_open: bool,
    /// The part that has the keys.
    pub(crate) active: keys::Active,
    /// Where the changes were made, and what Undo or Redo asks.
    pub(crate) undoing: undoing::Undoing,
    pub release: ReleaseTab,
    /// The view Lists shows.
    pub lists: ListsView,
    /// The Project workspace's selected row last frame (a new one opens the right
    /// panel on it).
    pub project_selected: Option<crate::workspace::detail::Selected>,
    /// How the Project head's tabs, switch and actions share its rows (planned from last frame's widths).
    pub head_rows: crate::workspace::frame::HeadRows,
    /// The rect the page is shown in this frame (Draw's main view, Lists' companion), or `None`
    /// when it is laid out hidden under a hosted view: ECAD's hover, the zone and the go-to
    /// ring's click react only inside it.
    pub page_rect: Option<Rect>,
    /// A plain page switch (tree click, PgUp/PgDn, Back) asked for the page's stored view; a
    /// go-to keeps the view it set.
    pub restore_view: bool,
    /// A selected tag or label held by its grip: its text, the grip and where the button went down.
    pub(crate) grip_drag: Option<(ecad_canvas::doc::Handle, usize, egui::Pos2)>,
    /// The wire's number a press went down on, until the button comes up.
    pub(crate) number_drag: Option<clicks::NumberDrag>,
    /// What a press went down on that goes with the pointer, until the button comes up.
    pub(crate) carry: Option<clicks::Carry>,
    /// What clicks and selection windows take.
    pub filter: ecad_engine::pointer::filter::Filter,
    /// The bottom bar's filter menu is to open.
    pub(crate) open_filter: bool,
    /// The drawing, its revision and the filter that the objects left out were found for.
    pub(crate) filtered: Option<(u64, u64, ecad_engine::pointer::filter::Filter)>,
    /// The last press on the page, until what the page view picked there is read.
    pub(crate) page_press: Option<clicks::PagePress>,
    /// The zoom % being typed in the bottom bar, while its box is open.
    pub(crate) zoom_edit: Option<String>,
    /// Library opened the symbol search: it closes again when another workspace is shown.
    search_from_library: bool,
    /// The project whose views were applied, and the page whose view is shown.
    view_of: Option<(String, Option<PageId>)>,
    /// The shell's own share of the last frame, in milliseconds.
    pub frame_ms: f64,
    /// The bottom bar's page well.
    pub well: status_bar::Well,
    /// When the project last became saved in this session (`HH:MM`, local) and whether that was
    /// a save or the open; the save state last frame and the project it was for.
    pub saved_at: Option<(String, status_bar::Since)>,
    pub saved_was: Option<(status_bar::SaveState, u64)>,
    /// The page in front when the page well's + last added one after it that waits in the other workspace, and that page.
    pub(crate) waits_behind: Option<(PageId, PageId)>,
    /// ECAD draws the window's frame: the title bar has the window's buttons and moves the window.
    pub window_buttons: bool,
    /// The page shown when the workspace last looked ([`App::keep_workspace`]), and the last
    /// page shown in Draw and in Panels.
    decided_for: Option<PageId>,
    last_page: [Option<PageId>; 2],
    /// The workspace and tab shown in the last frame.
    tab_seen: Option<(Workspace, Tab)>,
    /// The workspace and tab whose table [`Shell::lists`] was last set for.
    synced: Option<(Workspace, Tab)>,
    /// Draw or Panels shows its empty screen: no page of its own is open.
    pub no_page: bool,
    /// The page opened in Draw or in Panels while it was shown, and which of the two: there it is shown whatever its kind.
    opened_in: Option<(Workspace, PageId)>,
    /// Where the page shown was deleted and nothing was opened since.
    pub(crate) left_empty: Option<LeftEmpty>,
    /// Panels ▸ Manage' tables and picture.
    pub panels: crate::panels::PanelsView,
    /// Devices ▸ Structure's two lists.
    pub structure: crate::devices::structure::StructureView,
    /// The field PLC ▸ Network's buttons go to in Properties, until it is drawn.
    pub(crate) network_wanted: Option<crate::devices::network::Wanted>,
    /// Release ▸ Revisions' table.
    pub revisions: crate::publish::revisions::RevisionsView,
    /// Release ▸ Labels, once shown for the project open.
    pub labels: Option<Box<crate::reports::labels::LabelsView>>,
    /// Compare revisions, while it is open.
    pub compare: compare::CompareView,
    /// Library ▸ Parts' table.
    pub lib_parts: crate::library::parts::PartsView,
    pub lib_images: crate::library::images::ImagesView,
}

impl std::fmt::Debug for Shell {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct(tr!("shell.shell")).field("state", &self.state).finish_non_exhaustive()
    }
}

impl Shell {
    /// A shell with the default state. (The right panel reads the app's `props` copy itself;
    /// the argument is kept for its callers.)
    pub fn new(_props: crate::settings::sheets::Shared) -> Self {
        Shell {
            state: ShellState::default(),
            home: home::Home::default(),
            cables_arranged: false,
            views: Views::default(),
            stored: (String::new(), String::new()),
            notes: Vec::new(),
            slots: None,
            seen: None,
            counters: Counters::default(),
            back: Vec::new(),
            forward: Vec::new(),
            last_visit: None,
            tools: tool_strip::ToolStrip::default(),
            slash_picker: crate::inspector::slash_picker::Picker::default(),
            settings_open: false,
            active: keys::Active::default(),
            undoing: undoing::Undoing::default(),
            release: ReleaseTab::default(),
            lists: ListsView::default(),
            project_selected: None,
            head_rows: crate::workspace::frame::HeadRows::One,
            page_rect: None,
            restore_view: false,
            grip_drag: None,
            number_drag: None,
            carry: None,
            filter: Default::default(),
            open_filter: false,
            filtered: None,
            page_press: None,
            zoom_edit: None,
            search_from_library: false,
            view_of: None,
            frame_ms: 0.0,
            well: status_bar::Well::default(),
            saved_at: None,
            saved_was: None,
            waits_behind: None,
            window_buttons: false,
            decided_for: None,
            last_page: [None; 2],
            tab_seen: None,
            synced: None,
            no_page: false,
            opened_in: None,
            left_empty: None,
            panels: crate::panels::PanelsView::default(),
            lib_parts: crate::library::parts::PartsView::default(),
            lib_images: crate::library::images::ImagesView::default(),
            network_wanted: None,
            revisions: crate::publish::revisions::RevisionsView::default(),
            labels: None,
            compare: compare::CompareView::default(),
            structure: crate::devices::structure::StructureView::default(),
        }
    }

    /// The pages Draw and Panels showed were another project's.
    pub(crate) fn forget_pages(&mut self) {
        self.decided_for = None;
        self.last_page = [None; 2];
        self.opened_in = None;
        self.left_empty = None;
    }

    /// Take the stored shell state and views (eframe storage); an unreadable value starts with
    /// the default and leaves one line for the command history. The project always opens on
    /// Draw, whichever workspace was shown when the app last closed. The right panel starts closed but for its
    /// pinned cards ([`crate::shell::cards::Cards::start`]), without the Text panel over it.
    pub fn load(&mut self, shell: Option<&str>, views: Option<&str>) {
        let (state, a) = ShellState::from_stored(shell);
        let (views, b) = Views::from_stored(views);
        self.state = state;
        self.state.workspace = Workspace::Draw;
        self.state.card_open.start();
        self.state.text_panel = false;
        // Settings stored by another release: ECAD was updated since. With none stored it is new here.
        self.home.updated = shell.is_some() && self.state.news_seen != whats_new::release();
        if !self.home.updated {
            self.state.news_seen = whats_new::release().to_string();
        }
        self.views = views;
        self.notes.extend(a.into_iter().chain(b));
        self.stored = (self.state.to_stored(), self.views.to_stored());
    }

    /// What to store when it changed since the last call: `(shell, views)`, each `None` when
    /// unchanged.
    pub fn to_save(&mut self) -> (Option<String>, Option<String>) {
        let (s, v) = (self.state.to_stored(), self.views.to_stored());
        let shell = (s != self.stored.0).then(|| s.clone());
        let views = (v != self.stored.1).then(|| v.clone());
        self.stored = (s, v);
        (shell, views)
    }
}

/// The ECAD style of a slot's background.
pub(crate) fn fill(ui: &egui::Ui, rect: Rect, c: ecad_model::palette::Color) {
    ui.painter().rect_filled(rect, 0.0, ecad_widgets::color(c));
}

/// A child `Ui` filling `rect`.
pub(crate) fn in_rect<R>(ui: &mut egui::Ui, rect: Rect, id: &str, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    ui.scope_builder(egui::UiBuilder::new().id_salt(id).max_rect(rect).layout(egui::Layout::top_down(egui::Align::Min)), |ui| {
        ui.set_clip_rect(rect);
        add(ui)
    })
    .inner
}

/// A floating window of today's (Reports, Release, Print Book, symbol search) hosted in a slot:
/// filling `host`, without a title bar, not movable. `None` leaves the window as it was.
pub(crate) fn hosted(window: egui::Window<'_>, host: Option<Rect>) -> egui::Window<'_> {
    match host {
        Some(r) => window.title_bar(false).movable(false).resizable(false).collapsible(false).fixed_rect(r.shrink(ecad_widgets::tokens::space::XS)),
        None => window,
    }
}

/// [`hosted`] as a method, so a window's builder chain (and its body's indentation) stays as it
/// was: `egui::Window::new(..).open(&mut open).hosted(self.host).show(ctx, ..)`.
/// The empty screen left where the page shown was deleted: it stays until the person goes somewhere, another page is
/// shown, or the page is back.
#[derive(Debug, Clone, Copy)]
pub(crate) struct LeftEmpty {
    workspace: Workspace,
    tab: Tab,
    active: Option<PageId>,
    deleted: PageId,
}

/// Whether workspace `w` is for panel layout pages (Panels) or the others (Draw, Simulation); `None` where it is for no kind.
fn own_kind(w: Workspace) -> Option<bool> {
    match w {
        Workspace::Draw | Workspace::Simulation => Some(false),
        Workspace::Panels => Some(true),
        _ => None,
    }
}

fn is_layout(page: &ecad_model::Page) -> bool {
    matches!(page.kind, ecad_model::PageKind::PanelLayout { .. })
}

pub(crate) trait Hosted {
    fn hosted(self, host: Option<Rect>) -> Self;
}

impl Hosted for egui::Window<'_> {
    fn hosted(self, host: Option<Rect>) -> Self {
        hosted(self, host)
    }
}

/// Fit all of `cad`'s drawing in `rect`: its sheet frame where it has one, else what is drawn.
fn fit_whole(cad: &mut ecad_canvas::view::CadApp, rect: Rect) -> bool {
    let Ok(d) = cad.session.doc() else { return false };
    let mut b = ecad_canvas::geom::Bounds2::default();
    for e in d.model.iter().filter(|e| e.common.layer == ecad_electrical::pages::frames::LAYER) {
        b = b.union(&ecad_canvas::doc::entity_bounds(d, e, 0));
    }
    if b.is_empty() {
        return app::zoom_to_drawn(cad);
    }
    fit_bounds(cad, b, rect)
}

/// [`App::fit_bounds`] of `cad`.
fn fit_bounds(cad: &mut ecad_canvas::view::CadApp, b: ecad_canvas::geom::Bounds2, rect: Rect) -> bool {
    let (bw, bh) = (b.max.x - b.min.x, b.max.y - b.min.y);
    let (w, h) = (f64::from(rect.width() - 2.0 * FIT_MARGIN), f64::from(rect.height() - 2.0 * FIT_MARGIN));
    if !(bw > 0.0 && bh > 0.0 && w > 0.0 && h > 0.0) {
        return false;
    }
    let scale = (w / bw).min(h / bh);
    // The view spans the whole canvas, which on a page runs under the floating ribbon: the sheet is
    // centred in `rect`, the part left clear.
    let canvas = cad.canvas.rect.filter(|c| c.contains_rect(rect)).unwrap_or(rect);
    let (dx, dy) = (f64::from(canvas.center().x - rect.center().x) / scale, f64::from(rect.center().y - canvas.center().y) / scale);
    let Ok(st) = cad.session.state_mut() else { return false };
    let mut view = st.view();
    view.center = ecad_canvas::geom::Vec2::new((b.min.x + b.max.x) / 2.0 + dx, (b.min.y + b.max.y) / 2.0 + dy);
    view.height = f64::from(canvas.height()) / scale;
    view.height.is_finite() && st.set_view(view)
}

impl App {
    /// The shell's state (workspace, panels, the developer switch).
    pub fn shell_state(&self) -> &ShellState {
        &self.shell.state
    }

    /// Go to workspace `w` for a button that leads there, remembering the visit for Back. The page shown stays: from
    /// elsewhere, one that leads to Draw's pages goes to Panels ▸ 2D Layout while a panel layout page is shown. The person's own choice of a
    /// workspace is [`App::choose_workspace`].
    pub fn set_workspace(&mut self, w: Workspace) {
        if w == Workspace::Draw && self.shell.state.workspace != Workspace::Draw && self.panel_page_shown() {
            self.enter(Workspace::Panels);
            self.shell.state.set_tab(Tab::Layout);
        } else {
            self.enter(w);
        }
    }

    fn enter(&mut self, w: Workspace) {
        if self.shell.state.workspace == w {
            return;
        }
        self.put_cards_back();
        self.shell.state.set_workspace(w);
        if w == Workspace::Simulation {
            // The page comes first there, whichever tab was shown last.
            self.shell.state.set_tab(Tab::Live);
        }
        self.shell.opened_in = None;
        // Beside a list the page is still shown.
        if !(self.shell.state.companion.is_some() && w.group() == crate::shell::WorkspaceGroup::Data) {
            self.end_command();
        }
        self.enter_workspace();
        // Add Reference left for its arrow in the Library goes on, back on a page.
        if w != Workspace::Library && self.leave_arrow_symbol() && own_kind(w).is_some() {
            self.resume_reference(true);
        }
    }

    /// End the running command, as Esc ends it. It runs on the page the person has left: waiting there unseen it would refuse
    /// what is done elsewhere. A command with a prompt inside another takes more than one cancel; at most a few are tried.
    pub(crate) fn end_command(&mut self) {
        for _ in 0..4 {
            if self.cad.session.running.is_none() {
                break;
            }
            self.cad.session.cancel();
        }
        self.after_logic();
    }

    /// Show `view` in its workspace and tab.
    pub fn show_list(&mut self, view: ListsView) {
        let (w, tab) = view.home();
        self.set_workspace(w);
        self.shell.state.set_tab(tab);
        self.shell.lists = view;
        self.shell.synced = Some((w, tab));
    }

    /// The book's first panel layout page (`panel`), or its first other page.
    fn first_page_of(&mut self, panel: bool) -> Option<PageId> {
        let ids: Vec<PageId> = self.panel.rows().iter().map(|r| r.id).collect();
        let p = self.project.clone()?;
        p.read(&mut self.cad.session, |p, _| {
            let pages = p.ledger.document().pages();
            ids.into_iter().find(|id| pages.get(id).is_some_and(|x| matches!(x.kind, ecad_model::PageKind::PanelLayout { .. }) == panel))
        })
        .ok()
        .flatten()
    }

    /// Whether the main view shows one of the data tables now.
    pub fn table_shown(&self) -> Option<ListsView> {
        ListsView::of(self.shell.state.workspace, self.shell.state.tab())
    }

    /// A workspace chosen by the person (the switcher, Ctrl+1 to Ctrl+9, Ctrl+0): Draw and Panels each show
    /// their own kind of page, the last one shown there, else the book's first, else their empty screen.
    pub fn choose_workspace(&mut self, w: Workspace) {
        self.walks();
        self.lead_to(w);
    }

    /// Show workspace `w` with its own kind of page, for a command that leads there.
    pub(crate) fn lead_to(&mut self, w: Workspace) {
        self.enter(w);
        self.shell.left_empty = None;
        self.shell.opened_in = None;
        let Some(panel) = own_kind(w).filter(|_| self.panel.active.is_some()) else { return };
        if self.panel_page_shown() != panel
            && let Some(page) = self.last_page_of(panel).or_else(|| self.first_page_of(panel))
        {
            self.shell.decided_for = Some(page);
            let _ = self.open_page_here(page);
        }
    }

    /// Whether the page open now is a panel layout page: one opened in this same frame counts.
    fn panel_page_shown(&mut self) -> bool {
        let Some(active) = self.page_open() else { return false };
        self.read_doc(|doc| doc.pages().get(&active).is_some_and(is_layout)).unwrap_or(false)
    }

    /// The page last shown in Panels (`panel`) or in Draw, while the project has it.
    fn last_page_of(&mut self, panel: bool) -> Option<PageId> {
        let last = self.shell.last_page.get(usize::from(panel)).copied().flatten()?;
        self.page_exists(last).then_some(last)
    }

    /// The pages of the workspace shown, where it is Draw or Panels.
    pub(crate) fn own_pages(&mut self) -> Option<std::collections::BTreeSet<PageId>> {
        let panel = own_kind(self.shell.state.workspace)?;
        self.read_doc(|doc| doc.pages().iter().filter(|(_, x)| is_layout(x) == panel).map(|(id, _)| *id).collect())
    }

    /// Open `page` where the person is, for a page picked among the pages (the Browser, the bottom bar): the workspace stays.
    /// Panels shows it in 2D Layout from Manage, which shows no page.
    ///
    /// # Errors
    /// As [`App::open_page_here`].
    pub(crate) fn pick_page(&mut self, page: PageId) -> Result<(), crate::AppError> {
        self.show_a_page_tab();
        self.open_page_here(page)
    }

    /// Panels ▸ 2D Layout, from Panels ▸ Manage, which shows no page.
    pub(crate) fn show_a_page_tab(&mut self) {
        if self.shell.state.workspace == Workspace::Panels && !self.main_is_page() {
            self.shell.state.set_tab(Tab::Layout);
        }
    }

    /// Whether the tab shown has the page as its main view, or the empty screen in its place.
    fn main_is_page(&self) -> bool {
        self.shell.state.workspace.shows_page(self.shell.state.tab())
    }

    /// Whether the main view shows the page now.
    pub(crate) fn page_in_main(&self) -> bool {
        self.main_is_page() && !self.shell.no_page
    }

    /// Whether the page has the keys, when no text box and no dialog has: it is on the screen, and was clicked last.
    pub(crate) fn canvas_active(&self) -> bool {
        self.page_in_main() && self.shell.active.part == keys::Part::Main
    }

    /// The page just opened is shown in the workspace the person is in, whatever its kind.
    pub(crate) fn page_opened_here(&mut self, page: PageId) {
        self.shell.left_empty = None;
        self.shell.opened_in = Some((self.shell.state.workspace, page));
    }

    /// Whether the page open now was opened in the workspace shown.
    pub(crate) fn opened_here(&self) -> bool {
        self.panel.active.is_some_and(|page| self.shell.opened_in == Some((self.shell.state.workspace, page)))
    }

    /// The page open in the project's page window.
    pub(crate) fn page_open(&mut self) -> Option<PageId> {
        self.project.clone()?.read(&mut self.cad.session, |p, _| p.active_page()).ok()?
    }

    /// Go to the workspace of the page just shown, for a button that leads to it: Panels ▸ 2D Layout for a panel layout page,
    /// Draw for any other. A list with the page beside it stays.
    pub(crate) fn follow_page(&mut self) {
        if self.page_open().is_none() {
            return;
        }
        let panel = self.panel_page_shown();
        match self.shell.state.workspace {
            Workspace::Draw | Workspace::Simulation if panel => {
                self.enter(Workspace::Panels);
                self.shell.state.set_tab(Tab::Layout);
            }
            Workspace::Panels if !panel && self.shell.state.workspace.shows_page(self.shell.state.tab()) => self.enter(Workspace::Draw),
            _ => {}
        }
    }

    /// Only the person changes workspace: the page a command or an agent has opened since the last frame (the page shown was
    /// `was`) is shown where they are. Where the page shown was deleted, the workspace shows a page of its own kind; a page
    /// of Panels' leaves its empty screen, and undo brings it back.
    fn keep_workspace(&mut self, was: Option<PageId>) {
        let active = self.panel.active;
        let shown_is_panel = self.panel_page_shown();
        let (w, tab) = (self.shell.state.workspace, self.shell.state.tab());
        if !self.main_is_page() {
            self.shell.opened_in = None;
            // Gone to a tab without the page.
            if self.shell.tab_seen != Some((w, tab)) && self.shell.page_rect.is_some() && self.shell.state.companion.is_none() {
                self.end_command();
            }
        }
        self.shell.tab_seen = Some((w, tab));
        let own = own_kind(w).filter(|_| w.shows_page(tab));
        let before = own.and_then(|panel| self.last_page_of(panel));
        if let Some(slot) = self.shell.last_page.get_mut(usize::from(shown_is_panel)) {
            *slot = active.or(*slot);
        }
        if let (Some(panel), Some(page)) = (own, active.filter(|_| active != was)) {
            if shown_is_panel && !panel {
                // Panels, gone to next, shows this page.
                self.shell.state.tabs.insert(Workspace::Panels, Tab::Layout);
            }
            match was.filter(|p| !self.page_exists(*p)) {
                None => self.shell.opened_in = Some((w, page)),
                Some(_) if !panel && !shown_is_panel => {}
                Some(deleted) => match before.or_else(|| if panel { None } else { self.first_page_of(false) }) {
                    Some(back) => {
                        let _ = self.open_page_here(back);
                        self.refresh_panel();
                    }
                    None => self.shell.left_empty = Some(LeftEmpty { workspace: w, tab, active, deleted }),
                },
            }
        }
        if let Some(e) = self.shell.left_empty {
            if self.page_exists(e.deleted) {
                self.shell.left_empty = None;
                let _ = self.open_page_here(e.deleted);
                self.refresh_panel();
            } else if (e.workspace, e.tab, e.active) != (w, tab, self.panel.active) {
                self.shell.left_empty = None;
            }
        }
        // 2D Layout and 3D go to the layout page of the enclosure meant, unless a page of another kind was opened there.
        if shown_is_panel || !self.opened_here() {
            self.three_d_sync();
        }
        let shown_is_panel = self.panel_page_shown();
        self.shell.no_page = self.panel.active.is_some()
            && own_kind(w).is_some_and(|panel| self.shell.left_empty.is_some() || (panel != shown_is_panel && !self.opened_here()));
        self.shell.decided_for = self.panel.active;
    }

    /// What the workspace shown needs open: what the lists read for the tables; Print Book's choices in Publish.
    fn enter_workspace(&mut self) {
        match self.shell.state.workspace {
            w if self.project_open() && w.group() == crate::shell::WorkspaceGroup::Data => self.open_reports(),
            // Publish shows Print Book's choices as its own view; Release
            // opens from its button (and History), floating.
            Workspace::Release if self.project_open() && self.dialogs.print_book.is_none() => self.open_print_book(None),
            _ => {}
        }
    }

    /// Lay out the shell and everything in it, for one frame.
    pub(crate) fn shell_ui(&mut self, ui: &mut egui::Ui) {
        let t0 = ecad_canvas::view::now_ms();
        for line in std::mem::take(&mut self.shell.notes) {
            self.cad.session.echo(line);
        }
        // A past revision or a sample open read-only: every table cell refuses its edit in the engine's words, as Properties.
        let why = self.project.clone().and_then(|p| p.read(&mut self.cad.session, |p, _| p.view_refusal()).ok()).flatten();
        // Nor may a cell be edited while an agent has control.
        let why = self.agent.control.person_refusal().or(why);
        ecad_widgets::table::lock_all(ui.ctx(), why.as_deref());
        // The Developer section and the Text panel are one: either opened opens both.
        let open = self.developer.open || self.shell.state.text_panel;
        (self.developer.open, self.shell.state.text_panel) = (open, open);
        self.library_sync();
        // The review drawer shows while a review or Compare is open.
        self.shell.state.review = self.drawer_review_tab().is_some();
        // A new workspace tab shows its table.
        let at = (self.shell.state.workspace, self.shell.state.tab());
        if self.shell.synced != Some(at) {
            self.shell.synced = Some(at);
            if let Some(view) = self.table_shown() {
                self.shell.lists = view;
            }
        }
        // Release ▸ Publish is Print Book's choices, Release ▸ Revisions the release.
        match (self.shell.state.workspace, self.shell.state.tab()) {
            (Workspace::Release, Tab::Publish) => self.shell.release = ReleaseTab::Publish,
            (Workspace::Release, Tab::Revisions) => self.shell.release = ReleaseTab::Revisions,
            _ => {}
        }
        let slots = layout::layout(ui.max_rect(), &self.shell.state);
        self.shell.slots = Some(slots);
        if self.shell.window_buttons {
            window_edges::show(ui);
        }
        // Settings, over everything; it takes Esc before the shell's keys, and every key that is left once it has drawn.
        keys::settings_keys(self, ui.ctx());
        crate::settings::show(self, ui);
        self.follow_recents(ui.ctx());
        home::new_dialog(self, ui.ctx());
        home::rename_dialog(self, ui.ctx());
        keys::function_keys(self, ui.ctx());
        // With no project open only the title bar and Home show.
        if !self.project_open() {
            self.home_frame(ui, &slots);
            self.shell.frame_ms = ecad_canvas::view::now_ms() - t0;
            return;
        }
        // Home over the project: the workspace is drawn under it and takes no keys.
        let home = self.shell.home.open;
        if home {
            let asking = self.shell.home.new.is_some() || self.shell.home.rename.is_some() || self.shell.settings_open || self.files.dialog.is_some();
            if !asking && crate::shell::keys::take_escape(ui.ctx()) {
                self.shell.home.open = false;
            }
        } else {
            self.shell.home.samples = None;
            self.shell.home.about = Default::default();
            keys::handle(self, ui.ctx(), &slots);
        }
        self.refresh_panel();
        self.simulation_goes_on(ui.ctx());
        self.plc_goes_on_beside(ui.ctx());
        self.follow_edits(ui.ctx());
        self.sync_props();
        self.track_pages();
        self.keep_workspace(self.shell.decided_for);
        self.track_visit();

        // The backdrop behind everything that floats (on a page the canvas covers it).
        fill(ui, ui.max_rect(), ecad_widgets::SHELL.backdrop);
        title_bar::show(self, ui, slots.title_bar);
        ribbon::show(self, ui, slots.ribbon, slots.one_row);
        // History's session groups and their Undo session.
        self.history_agent_sync();
        status_bar::show(self, ui, slots.status);
        left::show(self, ui, &slots);
        // Library and Publish's own views draw their own right column (no inspector rail).
        let own_right = self.shell.state.own_right();
        match self.shell.state.workspace {
            _ if own_right && self.shell.state.agent_over && !self.shell.state.text_panel => {
                crate::agent::panel::show(self, ui, slots.right);
            }
            Workspace::Library if own_right && !self.shell.state.text_panel => self.library_panel(ui, slots.right),
            _ if self.shell.state.no_right() => {}
            Workspace::Release if own_right && !self.shell.state.text_panel => self.publish_right(ui, slots.right),
            Workspace::Simulation => self.simulation_cards(ui, &slots),
            _ => crate::inspector::show(self, ui, &slots),
        }
        left::side_edges(self, ui, &slots);
        drawer::show(self, ui, &slots);
        compare::show(self, ui, &slots);
        self.shell.frame_ms = ecad_canvas::view::now_ms() - t0;
        self.main_view(ui, &slots);
        self.show_mark(ui);
        self.take_props();
        if home {
            let under = Rect::from_min_max(egui::pos2(ui.max_rect().left(), slots.title_bar.bottom()), ui.max_rect().max);
            home::show(self, ui.ctx(), under);
        }
        self.show_undo_question(ui.ctx());
    }

    /// One frame with no project open: the title bar, the dotted backdrop and Home on it, with
    /// The page view's frame laid out hidden (its input, dialogs and protective prompts run every frame).
    fn home_frame(&mut self, ui: &mut egui::Ui, slots: &Slots) {
        fill(ui, ui.max_rect(), ecad_widgets::SHELL.backdrop);
        self.shell.page_rect = None;
        in_rect(ui, slots.main, "ecad.shell.page", |ui| {
            ui.set_invisible();
            self.cad.hidden = true;
            self.cad.ui_embedded(ui);
        });
        let under = Rect::from_min_max(egui::pos2(ui.max_rect().left(), slots.title_bar.bottom()), ui.max_rect().max);
        crate::canvas::sheet::backdrop_dots(&ui.painter().with_clip_rect(under), under, under);
        title_bar::show(self, ui, slots.title_bar);
        home::show(self, ui.ctx(), under);
    }

    /// The main view (and the companion half): the page, or a hosted body.
    fn main_view(&mut self, ui: &mut egui::Ui, slots: &Slots) {
        let page_rect = if self.page_in_main() {
            Some(slots.main)
        } else if self.table_shown().is_some() {
            slots.companion
        } else {
            None
        };
        self.shell.page_rect = page_rect;
        self.leave_out_filtered();
        // Read before the page view's drawing takes the keys: Esc, or a click on the page shown.
        // A click on a bar or panel floating over the page is not a click on the page.
        let ctx = ui.ctx().clone();
        let (clicked, at) = ctx.input(|i| (i.pointer.primary_clicked(), i.pointer.interact_pos()));
        let click = clicked
            && self.cad.canvas.hover.is_none()
            && at.is_some_and(|at| {
                page_rect.is_some_and(|r| r.contains(at)) && ctx.layer_id_at(at).is_none_or(|l| l.order == egui::Order::Background)
            });
        let ring_input = (crate::shell::keys::escape_pressed(ui.ctx()), click);
        // The page view's frame runs every frame (input, capture, its dialogs and protective prompts);
        // when no page is shown its drawing is laid out hidden under the hosted view.
        let rect = page_rect.unwrap_or(slots.main);
        // Asked before the page takes the click: a double-click on a reference follows it, on any other text edits it.
        let followed = if self.simulation_shown() { None } else { self.double_clicked_reference(&ctx) };
        let row = followed.is_none() && self.lines_pointed_at(&ctx);
        self.cad.leave_double_click = followed.is_some() || row || self.simulation_shown();
        in_rect(ui, rect, "ecad.shell.page", |ui| {
            if page_rect.is_none() {
                ui.set_invisible();
            }
            self.take_typed_placing(&ctx);
            // Behind a dialog, or with a panel clicked last, it takes no keys either: Ctrl+C there is for what that shows.
            let is_active = self.canvas_active() && !keys::dialog_in_front(&ctx);
            self.cad.hidden = page_rect.is_none() || self.shell.home.open || self.shell.settings_open || !is_active;
            self.by_hand(|t| t.cad.ui_embedded(ui));
        });
        if let Some(shows) = followed {
            self.follow_reference(shows);
        }
        if row {
            self.show_picked_row();
        }
        self.drop_dragged(&ctx, page_rect);
        crate::canvas::paint(self, ui, page_rect);
        self.simulation_page(ui, page_rect);
        crate::agent::last_write::paint(self, ui, page_rect);
        self.clear_goto_ring(ring_input);
        // Right-click opens the wheel (no tool running); then the intent line.
        self.wheel_frame(ui);
        if let Some(h) = slots.handle {
            self.split_handle(ui, h, slots);
        }
        if let Some(c) = slots.companion
            && self.shell.state.workspace == Workspace::Draw
        {
            fill(ui, c, ecad_widgets::SHELL.bg);
        }
        let tab = self.shell.state.tab();
        match self.shell.state.workspace {
            _ if self.table_shown().is_some() => self.project_view(ui, slots.main),
            Workspace::Library => self.library_view(ui, slots.main),
            Workspace::Release if tab == Tab::Revisions && self.project_open() => self.revisions_view(ui, slots.main),
            Workspace::Release if tab == Tab::Labels && self.project_open() => self.labels_view(ui, slots.main),
            Workspace::Release => self.publish_main(ui, slots.main),
            Workspace::Wiring if tab == Tab::Potentials && self.project_open() => self.potentials_view(ui, slots.main),
            Workspace::Wiring if tab == Tab::WireTypes && self.project_open() => self.wire_types_view(ui, slots.main),
            Workspace::Panels if tab == Tab::PanelsManager && self.project_open() => self.panels_view(ui, slots.main),
            Workspace::Devices if tab == Tab::Structure && self.project_open() => self.structure_view(ui, slots.main),
            Workspace::Panels if tab == Tab::ThreeD && self.project_open() => self.three_d_card(ui, slots),
            Workspace::Simulation if tab == Tab::Manage && self.project_open() => self.simulation_manage(ui, slots.main),
            Workspace::Draw | Workspace::Panels | Workspace::Simulation if self.shell.no_page => self.empty_screen(ui, slots.main),
            _ => {}
        }
    }

    /// Whether a workspace shows the Device list now (the left panel's Devices tab then defers to it).
    pub fn lists_shows_devices(&self) -> bool {
        self.table_shown().is_some() && self.shell.lists == ListsView::Devices
    }

    /// Whether the Checks screen is shown now.
    pub fn lists_shows_checks(&self) -> bool {
        self.table_shown().is_some() && self.shell.lists == ListsView::Checks
    }

    /// Whether the Checks screen (Release ▸ Checks) is shown.
    pub fn checks_shown(&self) -> bool {
        self.lists_shows_checks()
    }

    /// Open the Checks screen: every check in the project (the bottom bar's counter, Home's Fix checks).
    pub fn show_checks(&mut self) {
        self.panel.checks.set_page(None);
        self.show_project_tab(ListsView::Checks);
    }

    /// Open the Checks screen on the checks of the page shown.
    pub(crate) fn show_page_checks(&mut self) {
        let page = self.panel.active;
        let named = page.and_then(|p| self.read_doc(|doc| (p, crate::checks::panel::page_name(doc, p))));
        self.panel.checks.set_page(named);
        self.show_project_tab(ListsView::Checks);
    }

    /// Open the Checks screen on the checks about what a list's row is, called `name`.
    pub(crate) fn show_checks_of(&mut self, about: ecad_electrical::checks::marks::Row, name: String) {
        self.panel.checks.list_about(about, name);
        self.show_project_tab(ListsView::Checks);
    }

    /// Whether `at` is over the page shown, with no window or popup above it there.
    pub fn over_shown_page(&self, ctx: &egui::Context, at: egui::Pos2) -> bool {
        self.shell.page_rect.is_some_and(|r| r.contains(at)) && ctx.layer_id_at(at).is_none_or(|l| l.order == egui::Order::Background)
    }

    /// Fit the drawing shown with a 24 px margin: a page with its frame and title block visible, one without a frame by what is
    /// drawn. `false`: it can't be fitted from here.
    pub fn fit_sheet(&mut self) -> bool {
        let Some(rect) = self.shell.slots.map(|s| self.clear_of_graph(s.clear())) else { return false };
        self.canvas_shown_mut().is_some_and(|c| fit_whole(c, rect))
    }

    /// Fit `b` (drawing units) of the drawing shown in `rect` with [`FIT_MARGIN`] px all round.
    pub fn fit_bounds(&mut self, b: ecad_canvas::geom::Bounds2, rect: Rect) -> bool {
        self.canvas_shown_mut().is_some_and(|c| fit_bounds(c, b, rect))
    }

    /// Fit the page in `rect`.
    pub fn fit_sheet_in(&mut self, rect: Rect) -> bool {
        fit_whole(&mut self.cad, rect)
    }

    /// The companion split's handle: drag to resize, double-click for the default.
    fn split_handle(&mut self, ui: &mut egui::Ui, h: Rect, slots: &Slots) {
        let r = ui.interact(h, egui::Id::unique("ecad.shell.split"), egui::Sense::click_and_drag());
        fill(ui, h, if r.hovered() || r.dragged() { ecad_widgets::SHELL.line_strong } else { ecad_widgets::SHELL.line });
        if r.hovered() || r.dragged() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
        }
        let Some(c) = &mut self.shell.state.companion else { return };
        if r.double_clicked() {
            c.ratio = state::COMPANION_RATIO;
        } else if r.dragged()
            && let Some(p) = r.interact_pointer_pos()
            && let Some(comp) = slots.companion
        {
            let room = (comp.right() - slots.main.left() - layout::SPLIT_HANDLE).max(1.0);
            c.ratio = ((p.x - slots.main.left()) / room).clamp(0.0, 1.0);
        }
    }

    /// Where the hosted windows go this frame, and which are drawn at all: symbol search in Library (floating elsewhere), Release
    /// or Print Book in Publish. What the lists read is opened with them.
    pub(crate) fn host_windows(&mut self) {
        if self.shell.slots.is_none() {
            return;
        }
        let w = self.shell.state.workspace;
        // Print Book closed (Cancel) is opened again while its workspace shows;
        // Release only when Publish is entered or asked for (it closes after releasing).
        let table = self.table_shown().is_some();
        match w {
            _ if table && self.project_open() => self.open_reports(),
            Workspace::Release if self.project_open() && self.dialogs.print_book.is_none() => self.open_print_book(None),
            _ => {}
        }
        if let Some(r) = &mut self.dialogs.reports {
            r.parts_shown = table && self.shell.lists.lists_parts();
        }
        // The Library shows its own browser; the search (Ctrl+Space) floats everywhere.
        self.search.host = None;
        if w != Workspace::Library && std::mem::take(&mut self.shell.search_from_library) {
            self.search.open = false;
        }
        // The Release dialog floats over Release ▸ Publish; Print Book's dialog is never drawn, Publish's
        // own view sets its choices ([`crate::publish`]).
        if let Some(d) = &mut self.dialogs.release {
            d.host = None;
            d.hidden = w != Workspace::Release;
        }
        if let Some(d) = &mut self.dialogs.print_book {
            d.host = None;
            d.hidden = true;
        }
    }

    /// The dots on pages changed while another page was shown (Pages): from the
    /// change feed, only when its count moved; the Pages rows are not rebuilt for it.
    fn track_pages(&mut self) {
        let Some(p) = self.project.clone().filter(|p| p.is_attached(&self.cad.session)) else {
            self.panel.changed.clear();
            self.shell.seen = None;
            return;
        };
        let serial = self.seen.project_serial;
        let seen = self.shell.seen;
        let r = p.read(&mut self.cad.session, |p, _| {
            let now = p.change_count();
            match seen {
                Some((s, n)) if s == serial && n == now => None,
                Some((s, n)) if s == serial => Some((now, p.changes_since(n), p.active_page())),
                _ => Some((now, Some(BTreeSet::new()), p.active_page())),
            }
        });
        let Ok(Some((now, touched, active))) = r else { return };
        if seen.is_some_and(|(s, _)| s != serial) || seen.is_none() {
            self.panel.changed.clear();
        }
        // A rolled-over feed marks nothing: what changed is no longer known page by page.
        for page in touched.unwrap_or_default() {
            if Some(page) != active {
                self.panel.changed.insert(page);
            }
        }
        self.shell.counters.dots += 1;
        self.shell.seen = Some((serial, now));
    }

    /// Note the page and workspace shown for Back, clear the shown page's dot and keep each
    /// page's view (zoom and centre) for the project.
    fn track_visit(&mut self) {
        let page = self.panel.active;
        if let Some(pg) = page {
            self.panel.changed.remove(&pg);
        }
        let now = Visit { workspace: self.shell.state.workspace, page: page.filter(|_| !self.shell.no_page) };
        if self.shell.last_visit != Some(now) {
            if let Some(prev) = self.shell.last_visit
                && self.shell.back.last() != Some(&prev)
            {
                self.shell.back.push(prev);
                if self.shell.back.len() > 64 {
                    self.shell.back.remove(0);
                }
            }
            self.shell.last_visit = Some(now);
        }
        self.sync_page_view(page);
    }

    /// Go back (or forward) one visit.
    pub fn go_back(&mut self, forward: bool) {
        self.walks();
        let (from, to) = if forward { (&mut self.shell.forward, &mut self.shell.back) } else { (&mut self.shell.back, &mut self.shell.forward) };
        let Some(v) = from.pop() else { return };
        if let Some(cur) = self.shell.last_visit {
            to.push(cur);
        }
        // The visit we go to is not pushed again.
        self.shell.last_visit = Some(v);
        self.enter(v.workspace);
        match v.page {
            Some(pg) if self.panel.active != Some(pg) => {
                self.shell.restore_view = true;
                let _ = self.open_page_here(pg);
            }
            Some(pg) => self.page_opened_here(pg),
            None => {}
        }
    }

    /// Show the sheet or page before or after the shown one (PgUp, PgDn): a report's sheets in turn, then the
    /// page before or after it in page order, of Draw's or Panels' own there; going back into a report shows its last sheet.
    pub fn step_page(&mut self, next: bool) {
        let s = self.panel.sheets().clone();
        if let Some(pg) = s.page.filter(|p| self.panel.active == Some(*p)) {
            let to = if next { s.shown.checked_add(1) } else { s.shown.checked_sub(1) };
            if let Some(k) = to.filter(|k| *k < s.numbers.len()) {
                self.show_sheet(pg, k);
                return;
            }
        }
        let own = self.own_pages();
        // A page of the other kind opened here is stepped from where it stands in the book.
        let shown = self.panel.active.filter(|_| !self.shell.no_page);
        let steps = |id: &PageId| Some(*id) == shown || own.as_ref().is_none_or(|own| own.contains(id));
        let rows: Vec<PageId> = self.panel.rows().iter().map(|r| r.id).filter(steps).collect();
        let at = shown.and_then(|a| rows.iter().position(|r| *r == a));
        let to = match at {
            Some(i) if next => rows.get(i + 1),
            Some(i) => i.checked_sub(1).and_then(|j| rows.get(j)),
            None => rows.first(),
        };
        if let Some(pg) = to.copied() {
            self.shell.restore_view = true;
            let _ = self.open_page_here(pg);
            if !next {
                let last = self.project.clone().and_then(|p| {
                    p.read(&mut self.cad.session, |p, _| ecad_electrical::pages::generated::sheets_of(p.ledger.document(), pg, p.last_reports())).ok()
                });
                if let Some(n) = last.filter(|n| *n > 1) {
                    self.show_sheet(pg, n - 1);
                }
            }
        }
    }

    /// Keep the page views: the shown page's view is recorded every frame it
    /// changes; a page shown again (or a project opened again) gets its view back.
    fn sync_page_view(&mut self, page: Option<PageId>) {
        let Some(pid) = self.project_key() else {
            self.shell.view_of = None;
            return;
        };
        let changed = self.shell.view_of.as_ref() != Some(&(pid.clone(), page));
        // Taken every frame: it asks for the page change it came with (or none).
        let restore = std::mem::take(&mut self.shell.restore_view);
        if changed {
            let opened = self.shell.view_of.as_ref().is_none_or(|(p, _)| *p != pid);
            // The workspace is not restored: a project always opens on Draw.
            if opened {
                self.shell.views.open(&pid);
            }
            // Only a plain page switch, or the project opened again, restores the stored view: a
            // go-to (a check, a device, a Terminals row's place, a reference) keeps the view it set.
            if (restore || opened)
                && let Some(v) = page.and_then(|pg| self.shell.views.projects.get(&pid).and_then(|p| p.pages.get(&pg.hex())).copied())
                && let Ok(st) = self.cad.session.state_mut()
            {
                let mut view = st.view();
                view.center = ecad_canvas::geom::Vec2::new(v.cx, v.cy);
                view.height = v.height;
                let _ = st.set_view(view);
            }
            self.shell.view_of = Some((pid.clone(), page));
        }
        let Some(pg) = page else { return };
        let Ok(st) = self.cad.session.state() else { return };
        let v = st.view();
        let now = state::PageView { cx: v.center.x, cy: v.center.y, height: v.height };
        let entry = self.shell.views.projects.entry(pid).or_default();
        if now.usable() && entry.pages.get(&pg.hex()) != Some(&now) {
            entry.pages.insert(pg.hex(), now);
        }
        entry.last_page = Some(pg.hex());
    }

    /// The open project's stable ID, as the views key.
    pub(crate) fn project_key(&mut self) -> Option<String> {
        let p = self.project.clone().filter(|p| p.is_attached(&self.cad.session))?;
        p.read(&mut self.cad.session, |p, _| p.id.hex()).ok()
    }
}
