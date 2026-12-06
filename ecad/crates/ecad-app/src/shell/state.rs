//! What the shell remembers: the [`ShellState`] (panels, the developer switch; its workspace is
//! stored but a project always opens on Draw) and, per project, each page's zoom and centre and the
//! last page ([`Views`]). Both live in eframe's app storage, never in the `.ecad` file: a view is
//! how one person looks at a project, not part of it.
//!
//! An unreadable stored value falls back to the default and says so in one line; it never stops
//! start-up. Hover, selection, open flyouts and scroll positions are not kept.

use ecad_text_macros::tr;
use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// The eframe storage keys.
pub const SHELL_KEY: &str = "shell";
pub const VIEWS_KEY: &str = "views";
/// At most this many projects' views are kept (the least recently opened is dropped).
pub(crate) const MAX_PROJECTS: usize = 32;
/// At most this many pages' views are kept per project.
pub const MAX_PAGES: usize = 4096;
/// The companion's default share of the main view.
pub(crate) const COMPANION_RATIO: f32 = 0.5;

/// The four workspaces: a workspace changes the main view and the tool strip only.
/// Lists is shown as **Project** on screen; the variant keeps its name until the Project
/// workspace itself is rebuilt.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Workspace {
    #[default]
    Draw,
    Lists,
    Library,
    Publish,
}

impl Workspace {
    pub const ALL: [Workspace; 4] = [Workspace::Draw, Workspace::Lists, Workspace::Library, Workspace::Publish];

    /// Its name in the segmented control.
    pub fn label(self) -> &'static str {
        match self {
            Workspace::Draw => tr!("commands.actions.draw"),
            Workspace::Lists => tr!("inspector.checks_tab.project"),
            Workspace::Library => tr!("shell.state.library"),
            Workspace::Publish => tr!("shell.state.publish"),
        }
    }

    pub fn index(self) -> usize {
        match self {
            Workspace::Draw => 0,
            Workspace::Lists => 1,
            Workspace::Library => 2,
            Workspace::Publish => 3,
        }
    }

    pub fn from_index(i: usize) -> Option<Workspace> {
        Workspace::ALL.get(i).copied()
    }
}

/// The panels the tool strip opens beside it (Book, Devices, History; navigation
/// only). `Pages` is the Book.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum LeftTab {
    #[default]
    Pages,
    Devices,
    History,
}

impl LeftTab {
    pub const ALL: [LeftTab; 3] = [LeftTab::Pages, LeftTab::Devices, LeftTab::History];

    pub fn index(self) -> usize {
        match self {
            LeftTab::Pages => 0,
            LeftTab::Devices => 1,
            LeftTab::History => 2,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            LeftTab::Pages => crate::text::label(BOOK),
            LeftTab::Devices => crate::text::label(crate::pages::project_panel::DEVICES_TAB),
            LeftTab::History => crate::text::label(crate::history::panel::HISTORY_TAB),
        }
    }
}

/// The Book panel's name on the strip (the Project panel's Pages tab).
pub(crate) const BOOK: &str = "Book";

/// How the Book panel shows its pages: a thumbnail beside each row, or
/// plain rows.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum BookView {
    #[default]
    Thumbnails,
    List,
}

/// The panel slot's state: which panel the strip opened, if any, and which panel is pinned.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LeftState {
    pub tab: LeftTab,
    /// No panel is open (the default, both sides closed).
    pub collapsed: bool,
    /// The width of each tab, in [`LeftTab::index`] order.
    pub width_per_tab: [f32; 3],
    /// The one pinned panel: it docks and the drawing
    /// moves over for it. Any other panel floats over the drawing and closes when drawing starts.
    /// Pinning another unpins this one. Book starts pinned.
    pub pinned: Option<LeftTab>,
    /// Book's thumbnails or list.
    pub book_view: BookView,
}

impl Default for LeftState {
    fn default() -> Self {
        LeftState {
            tab: LeftTab::Pages,
            collapsed: true,
            width_per_tab: LeftTab::ALL.map(crate::shell::layout::default_width),
            pinned: Some(LeftTab::Pages),
            book_view: BookView::Thumbnails,
        }
    }
}

impl LeftState {
    /// The open panel floats over the drawing (it is not the pinned one).
    pub fn floats(&self) -> bool {
        !self.collapsed && self.pinned != Some(self.tab)
    }
}

/// What the companion half shows: Reports beside the page in Draw, the page beside
/// Reports in Lists.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Companion {
    /// The main view's share of the width (the companion takes the rest).
    pub ratio: f32,
}

impl Default for Companion {
    fn default() -> Self {
        Companion { ratio: COMPANION_RATIO }
    }
}

/// The inspector's tabs: one labelled button each on its collapsed rail.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum RightTab {
    #[default]
    Device,
    Layout,
    Checks,
    /// The Agent panel: on the rail while agent access is on, a finished session's record is
    /// kept, or the panel is open; never open at the start.
    Agent,
}

impl RightTab {
    /// The inspector's own tabs (the Agent tab joins them on the rail when it is shown).
    pub const ALL: [RightTab; 3] = [RightTab::Device, RightTab::Layout, RightTab::Checks];

    pub fn label(self) -> &'static str {
        match self {
            RightTab::Device => tr!("commands.actions.device"),
            RightTab::Layout => tr!("reports.detail.layout"),
            RightTab::Checks => tr!("cables.list.checks"),
            RightTab::Agent => tr!("widgets.tokens.icon.agent"),
        }
    }
}

/// The interface theme a person chose, kept with the shell state.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Theme {
    /// Graphite, the default.
    #[default]
    Dark,
    Light,
}

impl Theme {
    /// The interface kit's theme.
    pub fn ui(self) -> ecad_widgets::Theme {
        match self {
            Theme::Dark => ecad_widgets::Theme::Dark,
            Theme::Light => ecad_widgets::Theme::Light,
        }
    }
}

/// The shell's remembered state.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ShellState {
    pub workspace: Workspace,
    pub left: LeftState,
    /// The inspector shows as its 56 px rail (the default).
    pub right_collapsed: bool,
    /// The inspector's tab.
    pub right_tab: RightTab,
    pub companion: Option<Companion>,
    /// The Text panel over the right panel (Ctrl+/).
    pub text_panel: bool,
    /// The developer switch: CADCraft's own interface inside the main view.
    pub cad_chrome: bool,
    /// The sheet the page is drawn on (`ui.sheet`), per person: Paper, Follow
    /// (the interface theme) or Dark; the screen only.
    pub sheet: crate::canvas::Sheet,
    /// The interface theme, the top bar's light/dark switch.
    pub theme: Theme,
    /// The interface scale (Ctrl+= and Ctrl+-, or CADCraft's Options): the size of every panel,
    /// menu and dialog, 1 being the system's own.
    pub interface_scale: f32,
    /// The interface language (`ui.language`, Settings ▸ Appearance), per computer.
    pub language: crate::languages::Language,
    /// The Library shows the symbol builder (its tool strip, and the 380 px right
    /// panel). View state, never stored.
    #[serde(skip)]
    pub builder: bool,
    /// A symbol review or Compare is shown in the drawer under the canvas. View
    /// state, set each frame, never stored.
    #[serde(skip)]
    pub review: bool,
    /// Compare revisions is open over the canvas. View state, never stored.
    #[serde(skip)]
    pub compare: bool,
    /// The Agent panel is drawn over Library's or Publish's right column (`ui.agentpanel on`
    /// there). View state, never stored.
    #[serde(skip)]
    pub agent_over: bool,
}

impl Default for ShellState {
    fn default() -> Self {
        ShellState {
            workspace: Workspace::Draw,
            left: LeftState::default(),
            right_collapsed: true,
            right_tab: RightTab::Device,
            companion: None,
            text_panel: false,
            cad_chrome: false,
            sheet: crate::canvas::Sheet::Paper,
            theme: Theme::Dark,
            interface_scale: 1.0,
            language: crate::languages::Language::Auto,
            builder: false,
            review: false,
            compare: false,
            agent_over: false,
        }
    }
}

impl ShellState {
    /// The state stored under [`SHELL_KEY`], or the default and the line saying why when the
    /// value cannot be read. `None` (nothing stored) is the default without a line.
    pub fn from_stored(stored: Option<&str>) -> (ShellState, Option<String>) {
        let (mut state, line): (ShellState, _) = read(stored, tr!("shell.state.shell_layout"));
        state.interface_scale = usable_scale(state.interface_scale);
        (state, line)
    }

    /// The text stored under [`SHELL_KEY`].
    pub fn to_stored(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }
}

/// The interface scales kept: anything outside (or not a number) is the system's own size.
pub const INTERFACE_SCALES: std::ops::RangeInclusive<f32> = 0.25..=4.0;

/// `scale` when it is a usable interface scale ([`INTERFACE_SCALES`]), else 1.
pub(crate) fn usable_scale(scale: f32) -> f32 {
    if INTERFACE_SCALES.contains(&scale) { scale } else { 1.0 }
}

/// One page's view: centre and visible height, in drawing units.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PageView {
    pub cx: f64,
    pub cy: f64,
    pub height: f64,
}

impl PageView {
    /// Usable as a view: finite, with a positive height.
    pub fn usable(&self) -> bool {
        self.cx.is_finite() && self.cy.is_finite() && self.height.is_finite() && self.height > 0.0
    }
}

/// One project's views.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ProjectViews {
    /// By page ID (hex).
    pub pages: BTreeMap<String, PageView>,
    pub last_page: Option<String>,
    /// When it was last opened, as a counter (larger is more recent).
    pub opened: u64,
}

/// Every project's views, by project ID (hex), at most [`MAX_PROJECTS`].
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Views {
    pub projects: BTreeMap<String, ProjectViews>,
}

impl Views {
    /// The views stored under [`VIEWS_KEY`], as [`ShellState::from_stored`].
    pub fn from_stored(stored: Option<&str>) -> (Views, Option<String>) {
        let (mut v, line): (Views, _) = read(stored, tr!("shell.state.page_views"));
        v.cap();
        (v, line)
    }

    pub fn to_stored(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }

    /// The project's views, marked as the most recently opened; the oldest project is dropped
    /// beyond [`MAX_PROJECTS`].
    pub fn open(&mut self, project: &str) -> &mut ProjectViews {
        let next = self.projects.values().map(|p| p.opened).max().unwrap_or(0).saturating_add(1);
        let entry = self.projects.entry(project.to_string()).or_default();
        entry.opened = next;
        self.cap();
        self.projects.entry(project.to_string()).or_default()
    }

    /// Keep the [`MAX_PROJECTS`] most recently opened projects and [`MAX_PAGES`] pages each.
    fn cap(&mut self) {
        while self.projects.len() > MAX_PROJECTS {
            let Some(oldest) = self.projects.iter().min_by_key(|(_, p)| p.opened).map(|(k, _)| k.clone()) else { break };
            self.projects.remove(&oldest);
        }
        for p in self.projects.values_mut() {
            p.pages.retain(|_, v| v.usable());
            while p.pages.len() > MAX_PAGES {
                if p.pages.pop_last().is_none() {
                    break;
                }
            }
        }
    }
}

/// Read a stored JSON value, or the default and one line naming `what` when it is unreadable.
fn read<T: Default + for<'de> Deserialize<'de>>(stored: Option<&str>, what: &str) -> (T, Option<String>) {
    match stored {
        None => (T::default(), None),
        Some(text) => match serde_json::from_str(text) {
            Ok(v) => (v, None),
            Err(e) => (T::default(), Some(format!("The saved {what} could not be read ({e}); starting with the default."))),
        },
    }
}
