//! What the shell remembers: the [`ShellState`] (the tab of each workspace, panels, the developer
//! switch; its workspace is stored but a project always opens on Draw) and, per project, each page's zoom and centre and the
//! last page ([`Views`]). Both live in eframe's app storage, never in the `.ecadproj` file: a view is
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

/// The workspaces: one per job, each a focused space with its own ribbon tabs. The switcher
/// lists them in this order, and Ctrl+1 to Ctrl+9 follow it; Ctrl+0 is the tenth.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Workspace {
    /// Schematic, single-line and generated pages, and drawings made from 3D: the book's pages.
    #[default]
    Draw,
    /// Panel layout pages: the layout editor, and the enclosure side.
    Panels,
    Devices,
    /// Terminal strips and their bridges.
    Terminals,
    Plc,
    /// Wires, cables, connectors and potentials.
    Wiring,
    /// Power and heat.
    Calculations,
    /// Publishing (PDF, DXF), revisions and the project's checks.
    Release,
    Library,
    /// The pages with the circuit working on them ([`crate::simulation`]).
    Simulation,
}

/// The switcher's headings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkspaceGroup {
    Design,
    Data,
    Release,
    Library,
}

impl WorkspaceGroup {
    pub const ALL: [WorkspaceGroup; 4] = [WorkspaceGroup::Design, WorkspaceGroup::Data, WorkspaceGroup::Release, WorkspaceGroup::Library];

    /// Its heading in the switcher.
    pub fn label(self) -> &'static str {
        match self {
            WorkspaceGroup::Design => tr!("shell.workspace.group_design"),
            WorkspaceGroup::Data => tr!("shell.workspace.group_data"),
            WorkspaceGroup::Release => tr!("shell.workspace.release"),
            WorkspaceGroup::Library => tr!("shell.state.library"),
        }
    }
}

impl Workspace {
    /// In switcher order, which is the order of the work (Ctrl+1 to Ctrl+9, then Ctrl+0).
    pub const ALL: [Workspace; 10] = [
        Workspace::Draw,
        Workspace::Devices,
        Workspace::Terminals,
        Workspace::Plc,
        Workspace::Wiring,
        Workspace::Panels,
        Workspace::Calculations,
        Workspace::Simulation,
        Workspace::Library,
        Workspace::Release,
    ];

    /// Its name on the tile and in the switcher.
    pub fn label(self) -> &'static str {
        match self {
            Workspace::Draw => tr!("commands.actions.draw"),
            Workspace::Panels => tr!("shell.workspace.panels"),
            Workspace::Devices => tr!("devices.panel.devices"),
            Workspace::Terminals => tr!("reports.panel.terminals"),
            Workspace::Plc => crate::text::label(crate::shell::LISTS_PLC),
            Workspace::Wiring => tr!("commands.tools.wiring"),
            Workspace::Calculations => tr!("shell.workspace.calculations"),
            Workspace::Release => tr!("shell.workspace.release"),
            Workspace::Library => tr!("shell.state.library"),
            Workspace::Simulation => tr!("shell.workspace.simulation"),
        }
    }

    /// What it is for, one line in the switcher.
    pub fn purpose(self) -> &'static str {
        match self {
            Workspace::Draw => tr!("shell.workspace.draw_purpose"),
            Workspace::Panels => tr!("shell.workspace.panels_purpose"),
            Workspace::Devices => tr!("shell.switcher.devices_purpose"),
            Workspace::Terminals => tr!("shell.workspace.terminals_purpose"),
            Workspace::Plc => tr!("shell.switcher.plc_purpose"),
            Workspace::Wiring => tr!("shell.workspace.wiring_purpose"),
            Workspace::Calculations => tr!("shell.workspace.calculations_purpose"),
            Workspace::Release => tr!("shell.workspace.release_purpose"),
            Workspace::Library => tr!("shell.workspace.library_purpose"),
            Workspace::Simulation => tr!("shell.workspace.simulation_purpose"),
        }
    }

    /// The kind of workspace it is (the data workspaces keep the tables' rows ready).
    pub fn group(self) -> WorkspaceGroup {
        match self {
            Workspace::Draw | Workspace::Panels | Workspace::Simulation => WorkspaceGroup::Design,
            Workspace::Devices | Workspace::Terminals | Workspace::Plc | Workspace::Wiring | Workspace::Calculations => WorkspaceGroup::Data,
            Workspace::Release => WorkspaceGroup::Release,
            Workspace::Library => WorkspaceGroup::Library,
        }
    }

    /// Its icon on the tile and in the switcher.
    pub fn icon(self) -> ecad_widgets::Icon {
        use ecad_widgets::Icon;
        match self {
            Workspace::Draw => Icon::Pencil,
            Workspace::Panels => Icon::Rectangle,
            Workspace::Devices => Icon::DeviceGrid,
            Workspace::Terminals => Icon::TerminalBlockPin,
            Workspace::Plc => Icon::Plc,
            Workspace::Wiring => Icon::WireBend,
            Workspace::Calculations => Icon::Power,
            Workspace::Release => Icon::WorkspaceRelease,
            Workspace::Library => Icon::WorkspaceLibrary,
            Workspace::Simulation => Icon::WorkspaceSimulation,
        }
    }

    pub fn index(self) -> usize {
        Workspace::ALL.iter().position(|w| *w == self).unwrap_or(0)
    }

    pub fn from_index(i: usize) -> Option<Workspace> {
        Workspace::ALL.get(i).copied()
    }

    /// Its ribbon tabs, in order; every workspace ends with View. A report page in Draw has none of
    /// the tabs that draw ([`Tab::draws`]).
    pub fn tabs(self) -> &'static [Tab] {
        match self {
            Workspace::Draw => {
                &[Tab::Page, Tab::Place, Tab::Wire, Tab::Cable, Tab::Number, Tab::Modify, Tab::Annotate, Tab::Pages, Tab::Check, Tab::View]
            }
            Workspace::Panels => &[Tab::Layout, Tab::ThreeD, Tab::PanelsManager, Tab::View],
            Workspace::Devices => &[Tab::Devices, Tab::PartsList, Tab::PurchaseList, Tab::Structure, Tab::View],
            Workspace::Terminals => &[Tab::Strips, Tab::TerminalList, Tab::View],
            Workspace::Plc => &[Tab::Cards, Tab::IoList, Tab::Network, Tab::View],
            Workspace::Wiring => &[Tab::Wires, Tab::Cables, Tab::Connectors, Tab::Potentials, Tab::WireTypes, Tab::View],
            Workspace::Calculations => &[Tab::Power, Tab::Heat, Tab::View],
            Workspace::Release => &[Tab::Publish, Tab::Revisions, Tab::Labels, Tab::Checks, Tab::View],
            Workspace::Library => &[Tab::Symbols, Tab::Parts, Tab::TitleBlocks, Tab::Images, Tab::View],
            Workspace::Simulation => &[Tab::Live, Tab::Manage, Tab::View],
        }
    }

    /// The tab it opens on.
    pub fn first_tab(self) -> Tab {
        self.tabs().first().copied().unwrap_or(Tab::View)
    }

    /// Whether its main view is about the page (Draw, Simulation, and Panels' 2D Layout and 3D): another kind of page opened
    /// there is shown in Draw.
    pub fn shows_page(self, tab: Tab) -> bool {
        match self {
            Workspace::Draw => true,
            Workspace::Simulation => tab != Tab::Manage,
            Workspace::Panels => matches!(tab, Tab::Layout | Tab::ThreeD | Tab::View),
            _ => false,
        }
    }
}

/// A ribbon tab. Which workspace shows it is [`Workspace::tabs`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Tab {
    /// Draw's first tab: Home, with what is used all day, or Report on a report page.
    #[default]
    Page,
    Place,
    Wire,
    Cable,
    Number,
    Modify,
    Annotate,
    Pages,
    Check,
    View,
    /// Panels ▸ Manage: the enclosure of every location, and what is in the one picked.
    PanelsManager,
    /// Panels ▸ 2D Layout: the layout page.
    Layout,
    /// Panels ▸ 3D: the layout page with the link to 3D beside it.
    ThreeD,
    Devices,
    Structure,
    Strips,
    /// Terminals ▸ Terminal list: every terminal of every strip, with what lands on its clamps.
    TerminalList,
    Cards,
    /// PLC ▸ I/O list: every channel of every slot.
    IoList,
    Network,
    Wires,
    Cables,
    /// Wiring ▸ Connectors: every pin, with what lands on its socket and its plug.
    Connectors,
    Potentials,
    /// Wiring ▸ Wire types: each type with its sizes, and the figures of each size.
    WireTypes,
    Power,
    Heat,
    Publish,
    /// Release ▸ Checks: every check in the project.
    Checks,
    /// Devices ▸ Parts list: one row per part with its quantity (the BOM).
    PartsList,
    /// Devices ▸ Purchase list: what to order, one row per part for the whole project.
    PurchaseList,
    Revisions,
    /// Release ▸ Labels: the files for the label printer.
    Labels,
    Symbols,
    Parts,
    TitleBlocks,
    /// Library's pictures kept in the project.
    Images,
    /// Simulation ▸ Live: the page with the circuit working on it.
    Live,
    /// Simulation ▸ Manage: how it is set up, its tests and what came of them.
    Manage,
}

impl Tab {
    /// Whether it is one of Draw's tabs for drawing, which a report page has none of.
    pub fn draws(self) -> bool {
        matches!(self, Tab::Page | Tab::Place | Tab::Wire | Tab::Cable | Tab::Number | Tab::Modify | Tab::Annotate)
    }

    /// Its name on the ribbon (Draw's first tab has another on a report page: [`crate::shell::ribbon`]).
    pub fn label(self) -> &'static str {
        match self {
            Tab::Page => tr!("shell.title_bar.home"),
            Tab::Place => tr!("library.browser.place"),
            Tab::Wire => tr!("cables.list.wire"),
            Tab::Cable => tr!("cables.list.cable"),
            Tab::Number => tr!("wires.detail.number"),
            Tab::Modify => tr!("shell.ribbon.modify"),
            Tab::Annotate => tr!("shell.ribbon.annotate"),
            Tab::Pages => tr!("developer.debugger.pages"),
            Tab::Check => tr!("shell.workspace.check"),
            Tab::View => tr!("developer.debugger.view"),
            Tab::PanelsManager => tr!("shell.workspace.manage"),
            Tab::Layout => tr!("shell.workspace.layout_2d"),
            Tab::ThreeD => tr!("shell.workspace.three_d"),
            Tab::Devices => tr!("devices.panel.devices"),
            Tab::Structure => tr!("shell.workspace.structure"),
            Tab::Strips => tr!("shell.workspace.strips"),
            Tab::TerminalList => tr!("printed.terminal_list"),
            Tab::Connectors => tr!("library.browser.connectors"),
            Tab::IoList => tr!("generated.io_list"),
            Tab::Cards => tr!("shell.workspace.plc_tab"),
            Tab::Network => tr!("page_types.network"),
            Tab::Wires => tr!("devices.renumber_dialog.wires"),
            Tab::Cables => tr!("devices.renumber_dialog.cables"),
            Tab::Potentials => tr!("shell.workspace.potentials"),
            Tab::WireTypes => tr!("generated.wire_types"),
            Tab::Power => crate::text::label(crate::shell::LISTS_POWER),
            Tab::Heat => tr!("shell.workspace.heat"),
            Tab::Publish => tr!("shell.state.publish"),
            Tab::Checks => tr!("cables.list.checks"),
            Tab::PartsList => tr!("reports.list.parts_list"),
            Tab::PurchaseList => tr!("reports.list.purchase_list"),
            Tab::Revisions => tr!("inspector.page.revisions"),
            Tab::Labels => tr!("settings.sheets.labels"),
            Tab::Symbols => tr!("library.browser.symbols"),
            Tab::Parts => tr!("devices.detail.parts"),
            Tab::TitleBlocks => tr!("library.browser.title_blocks"),
            Tab::Images => tr!("library.images.tab"),
            Tab::Live => tr!("simulation.live"),
            Tab::Manage => tr!("shell.workspace.manage"),
        }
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
    /// The Symbol library card: every symbol by type; a tile starts placing it.
    SymbolLibrary,
}

impl LeftTab {
    pub const ALL: [LeftTab; 4] = [LeftTab::Pages, LeftTab::Devices, LeftTab::SymbolLibrary, LeftTab::History];

    pub fn index(self) -> usize {
        match self {
            LeftTab::Pages => 0,
            LeftTab::Devices => 1,
            LeftTab::History => 2,
            LeftTab::SymbolLibrary => 3,
        }
    }
}

/// How the Book panel shows its pages: a thumbnail beside each row, or
/// plain rows.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum BookView {
    #[default]
    Thumbnails,
    List,
}

/// How Book shows its pages (which cards are open is [`crate::shell::cards::Cards`]).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LeftState {
    /// Book's thumbnails or list.
    pub book_view: BookView,
}

impl Default for LeftState {
    fn default() -> Self {
        LeftState { book_view: BookView::Thumbnails }
    }
}

/// What the companion half shows: Reports beside the page in Draw, the page beside
/// Reports in Lists.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Companion {
    /// The main view's share of the width (the companion takes the rest).
    pub ratio: f32,
}

impl Default for Companion {
    fn default() -> Self {
        Companion { ratio: COMPANION_RATIO }
    }
}

/// The stored tabs whose names are tabs of the ribbon.
fn known_tabs<'de, D: serde::Deserializer<'de>>(d: D) -> Result<BTreeMap<Workspace, Tab>, D::Error> {
    let stored = BTreeMap::<Workspace, serde_json::Value>::deserialize(d)?;
    Ok(stored.into_iter().filter_map(|(w, t)| Some((w, serde_json::from_value(t).ok()?))).collect())
}

/// What is kept for each card, or the default when it was stored for another number of cards.
fn known_cards<'de, D: serde::Deserializer<'de>, T: Default + serde::de::DeserializeOwned>(d: D) -> Result<T, D::Error> {
    Ok(serde_json::from_value(serde_json::Value::deserialize(d)?).unwrap_or_default())
}

/// The shell's remembered state.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ShellState {
    pub workspace: Workspace,
    /// The tab each workspace last showed; Release opens on its first whatever it last showed. One the ribbon does not have is left out, so its workspace opens on its first.
    #[serde(deserialize_with = "known_tabs")]
    pub tabs: BTreeMap<Workspace, Tab>,
    /// The ribbon in one row at any window height (Preferences ▸ Layout); otherwise one row only
    /// in a window under [`crate::shell::layout::TWO_ROW_MIN_H`] tall.
    pub ribbon_one_row: bool,
    pub left: LeftState,
    /// Where the floating panel cards sit on a page ([`crate::shell::cards`]).
    pub cards: crate::shell::cards::CardPlaces,
    /// A card being dragged by its grip. View state, never stored.
    #[serde(skip)]
    pub card_drag: Option<crate::shell::cards::CardDrag>,
    /// The body height each open card's content asks for, in [`crate::shell::cards::Card::index`]
    /// order (0: as tall as there is room). View state, read each frame, never stored.
    #[serde(skip)]
    pub card_want: [f32; crate::shell::cards::Card::N],
    /// In the table workspaces the table sits at the right and Properties at the left.
    pub table_swapped: bool,
    /// How the PLC workspace's panels are arranged.
    #[serde(default)]
    pub plc_panels: PlcPanels,
    /// Wiring ▸ Cables' three panels: their order, top to bottom, and which are folded.
    pub cable_panels: ([usize; 3], [bool; 3]),
    /// The table's grip is being dragged (the pointer's x). View state, never stored.
    #[serde(skip)]
    pub table_drag: Option<f32>,
    /// The ribbon's Export asked for the shown table's rows (done where the clipboard is). View state.
    #[serde(skip)]
    pub table_export: Option<crate::commands::ribbon::TableExport>,
    /// The kind of file Export made last: first in its list.
    pub last_export: crate::commands::ribbon::TableExport,
    /// What Multi-wire drew last: its choices the next time.
    pub wire_set: ecad_engine::wires::multi::Choice,
    /// The strip and the type Terminal placed last.
    pub terminal: crate::shell::terminal_card::Kept,
    /// Where the tool card stands and how large it is.
    pub tool_card: crate::shell::tool_card::Kept,
    /// The person's favourite symbols, in every project, in the order they were added.
    pub favourites: Vec<ecad_model::naming::prefix::SymbolId>,
    /// The headings folded in Library ▸ Symbols.
    pub library_folded: std::collections::BTreeSet<crate::shell::symbol_library::Heading>,
    /// Where the bottom bar sits ([`crate::shell::cards::BarPlace`]).
    pub bar_place: crate::shell::cards::BarPlace,
    /// The bottom bar being dragged. View state, never stored.
    #[serde(skip)]
    pub bar_drag: Option<crate::shell::cards::BarDrag>,
    /// How tall each open card is (its "…" menu and its resize bar).
    #[serde(deserialize_with = "known_cards")]
    pub card_size: [crate::shell::cards::CardSize; crate::shell::cards::Card::N],
    /// How wide the cards of each side are, by dragging their inner edge, in [`crate::shell::cards::Column`]'s order;
    /// `None`: as each workspace has them.
    pub side_width: [Option<f32>; 2],
    /// The release whose What's new was read or closed here; empty: none yet.
    pub news_seen: String,
    /// Which cards are on, open and pinned, and Auto-collapse.
    #[serde(deserialize_with = "known_cards")]
    pub card_open: crate::shell::cards::Cards,
    /// Which of [`crate::shell::cards::Card::SELECTION`] were open on the pages when a table is shown, and beside the
    /// tables when a page is ([`ShellState::set_workspace`]). View state, never stored.
    #[serde(skip)]
    pub other_side_open: Option<[bool; crate::shell::cards::Card::SELECTION.len()]>,
    /// The pinned sections of the selection cards, by section id ([`crate::inspector`]).
    pub pinned_sections: std::collections::BTreeSet<String>,
    /// A list and the page side by side. No button opens it, so it is never kept from an earlier session.
    #[serde(skip)]
    pub companion: Option<Companion>,
    /// The Text panel over the right panel (Ctrl+/).
    pub text_panel: bool,
    /// Publish's Text weight: sheet text printed and exported in its font's regular face instead of semi-bold.
    pub print_regular_text: bool,
    /// What Release ▸ Publish groups the pages by, per person.
    pub publish_group: crate::publish::GroupBy,
    /// What the Print window was last printed with, on this computer.
    pub print: crate::publish::to_printer::Choice,
    /// The sheet's grid is shown (View ▸ Grid, the bottom bar's Grid), per person; the screen only.
    pub grid: bool,
    /// The grid is drawn as lines, not dots.
    pub grid_lines: bool,
    /// Every connection point's ring is shown (View ▸ Points, the bottom bar's Points), per person; the screen only. Hidden, a
    /// ring still shows under the pointer and while a tool that needs the points runs.
    pub points_shown: bool,
    /// A symbol placed is wired to the free points it faces (the bottom bar's Join in line), per person.
    pub join_in_line: bool,
    /// How far away these may be, in millimetres on the page (Settings ▸ Appearance), per person.
    pub join_in_line_mm: f64,
    /// The tool card asks about a cable as it is drawn (Settings ▸ Appearance), per person.
    pub ask_cable: bool,
    /// The theme in use, or Auto (`ui.theme`, the bottom bar, Settings ▸ Appearance), per computer.
    pub theme: crate::shell::theme::Choice,
    /// The person's light theme and their dark one, each any of the themes: what the top bar's light/dark button switches
    /// between, and Auto uses.
    #[serde(serialize_with = "crate::shell::theme::kept::word", deserialize_with = "crate::shell::theme::kept::light")]
    pub light_theme: ecad_widgets::Theme,
    #[serde(serialize_with = "crate::shell::theme::kept::word", deserialize_with = "crate::shell::theme::kept::dark")]
    pub dark_theme: ecad_widgets::Theme,
    /// The interface scale (Ctrl+= and Ctrl+-): the size of every panel,
    /// menu and dialog, 1 being the system's own.
    pub interface_scale: f32,
    /// The interface language (`ui.language`, Settings ▸ Appearance), per computer.
    pub language: crate::languages::Language,
    /// Where Settings opens (`ui.settingsopens`, Settings ▸ Appearance), per computer.
    pub settings_open_at: SettingsOpens,
    /// The section of Settings used last, by its [`crate::settings::Section::name`]; empty before the first.
    pub settings_section: String,
    /// Settings' list shows what is under Advanced.
    pub settings_advanced: bool,
    /// How a list longer than its room is shown (`ui.longlists`, Settings ▸ Appearance), per computer.
    pub long_lists: LongLists,
    /// The folder new projects go in (Settings ▸ Projects and copies), per computer; empty for ECAD's own.
    pub projects_folder: String,
    /// How many days' copies of a project are kept (Settings ▸ Projects and copies), per computer.
    pub copies_kept: u16,
    /// The folder of the daily copies; empty for ECAD's own.
    pub copies_folder: String,
    /// The folder for the 3D link (Settings ▸ Projects and copies), per computer; empty for the one in the home folder.
    pub link_folder: String,
    /// The supply last given for a trial of a circuit, offered for the next project.
    pub simulated_supply: String,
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
            tabs: BTreeMap::new(),
            ribbon_one_row: false,
            left: LeftState::default(),
            cards: crate::shell::cards::CardPlaces::default(),
            card_drag: None,
            card_want: [0.0; crate::shell::cards::Card::N],
            card_size: [crate::shell::cards::CardSize::Auto; crate::shell::cards::Card::N],
            side_width: [None; 2],
            news_seen: String::new(),
            card_open: crate::shell::cards::Cards::default(),
            other_side_open: None,
            pinned_sections: std::collections::BTreeSet::new(),
            bar_place: crate::shell::cards::BarPlace::Bottom,
            table_swapped: false,
            plc_panels: PlcPanels::default(),
            cable_panels: ([0, 1, 2], [false; 3]),
            table_drag: None,
            table_export: None,
            last_export: Default::default(),
            wire_set: Default::default(),
            terminal: Default::default(),
            tool_card: Default::default(),
            favourites: Vec::new(),
            library_folded: std::collections::BTreeSet::new(),
            bar_drag: None,
            companion: None,
            text_panel: false,
            print_regular_text: false,
            publish_group: crate::publish::GroupBy::default(),
            print: Default::default(),
            grid: true,
            grid_lines: false,
            points_shown: false,
            join_in_line: true,
            join_in_line_mm: ecad_electrical::wires::facing::WITHIN_MM,
            ask_cable: true,
            theme: crate::shell::theme::Choice::default(),
            light_theme: ecad_widgets::Theme::LIGHT,
            dark_theme: ecad_widgets::Theme::DARK,
            interface_scale: 1.0,
            language: crate::languages::Language::Auto,
            settings_open_at: SettingsOpens::default(),
            settings_section: String::new(),
            settings_advanced: false,
            long_lists: LongLists::Pages,
            projects_folder: String::new(),
            copies_kept: ecad_engine::copies::DAYS,
            copies_folder: String::new(),
            link_folder: String::new(),
            simulated_supply: crate::simulation::FIRST_SUPPLY.to_string(),
            builder: false,
            review: false,
            compare: false,
            agent_over: false,
        }
    }
}

impl ShellState {
    /// Show workspace `w`, on the tab it last showed; Release opens on Publish each time. The pages (Draw, Panels) and the tables each have their own open and closed cards about what is
    /// selected: a row picked in a table opens Device there, and leaves it on the pages as it was.
    pub fn set_workspace(&mut self, w: Workspace) {
        use crate::shell::cards::Card;
        let on_pages = |w: Workspace| w.group() == WorkspaceGroup::Design;
        let crosses = on_pages(self.workspace) != on_pages(w);
        if w == Workspace::Release && self.workspace != w {
            self.tabs.remove(&w);
        }
        self.workspace = w;
        if !crosses {
            return;
        }
        let here = Card::SELECTION.map(|c| self.card_open.open[c.index()]);
        if let Some(there) = self.other_side_open.replace(here) {
            for (c, open) in Card::SELECTION.into_iter().zip(there) {
                self.card_open.open[c.index()] = open;
            }
        }
    }

    /// Where the cards stand, how wide and tall they are and where the bottom bar sits, as ECAD starts with them. Which
    /// cards are on, open and pinned stays.
    pub fn reset_layout(&mut self) {
        let new = ShellState::default();
        self.cards = new.cards;
        self.card_size = new.card_size;
        self.side_width = new.side_width;
        self.tool_card = new.tool_card;
        self.bar_place = new.bar_place;
        self.table_swapped = new.table_swapped;
    }

    /// The tab `w` shows: the one it last showed, or its first.
    pub fn tab_of(&self, w: Workspace) -> Tab {
        self.tabs.get(&w).copied().filter(|t| w.tabs().contains(t)).unwrap_or_else(|| w.first_tab())
    }

    /// Whether the view shown draws its own right column (Library, Publish's own views) instead of the cards; Simulation ▸
    /// Manage and Release ▸ Labels have neither.
    pub fn own_right(&self) -> bool {
        match self.workspace {
            // The symbol builder keeps its own right column; the browser and the title blocks use Properties.
            Workspace::Library => self.builder,
            // Publish \u{25b8} Output has its own settings column; Revisions and Checks are tables with Properties.
            Workspace::Release => !matches!(self.tab(), Tab::Revisions | Tab::Checks),
            Workspace::Simulation => !self.workspace.shows_page(self.tab()),
            _ => false,
        }
    }

    /// Whether the view shown has all the width: Simulation ▸ Manage and Release ▸ Labels have no column at the right.
    pub(crate) fn no_right(&self) -> bool {
        matches!((self.workspace, self.tab()), (Workspace::Simulation, Tab::Manage) | (Workspace::Release, Tab::Labels))
            && !self.text_panel
            && !self.agent_over
    }

    /// The tab the workspace shown shows.
    pub fn tab(&self) -> Tab {
        self.tab_of(self.workspace)
    }

    /// Show tab `t` in the workspace shown (a tab it does not have is ignored).
    pub fn set_tab(&mut self, t: Tab) {
        if self.workspace.tabs().contains(&t) {
            self.tabs.insert(self.workspace, t);
        }
    }

    /// The state stored under [`SHELL_KEY`], or the default and the line saying why when the
    /// value cannot be read. `None` (nothing stored) is the default without a line.
    pub fn from_stored(stored: Option<&str>) -> (ShellState, Option<String>) {
        let (mut state, line): (ShellState, _) = read(stored, tr!("shell.state.shell_layout"));
        state.interface_scale = usable_scale(state.interface_scale);
        state.tabs.remove(&Workspace::Release);
        state.follow_tab();
        (state, line)
    }

    /// Show the tab the window was left on in the workspace it stands under, when the one it is stored for does not have it.
    fn follow_tab(&mut self) {
        let left_on = self.tabs.get(&self.workspace).copied().filter(|t| !self.workspace.tabs().contains(t));
        let Some(tab) = left_on else { return };
        if let Some(home) = Workspace::ALL.into_iter().find(|w| w.tabs().contains(&tab)) {
            self.tabs.remove(&self.workspace);
            self.workspace = home;
            self.tabs.insert(home, tab);
        }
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
    /// The output set Publish showed last, by its ID; none: Full booklet.
    pub output_set: Option<String>,
    /// What the person keeps for trying its circuit: how it is set up, their lists and the rows of the graph.
    #[serde(skip_serializing_if = "crate::simulation::lists::View::is_empty")]
    pub simulation: crate::simulation::lists::View,
    /// The tests of its circuit.
    #[serde(skip_serializing_if = "crate::simulation::script::KeptTests::is_empty")]
    pub simulated_tests: crate::simulation::script::KeptTests,
    /// When it was last opened, as a counter (larger is more recent).
    pub opened: u64,
}

/// Every project's views, by project ID (hex), at most [`MAX_PROJECTS`].
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Views {
    pub projects: BTreeMap<String, ProjectViews>,
    /// The project files worked on here, newest first, at most [`MAX_RECENT`]: Home's list.
    pub recent: Vec<Recent>,
}

/// At most this many project files are on Home's list; one with a star is never the one that goes.
pub const MAX_RECENT: usize = 50;

/// One project file on Home's list.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Recent {
    pub name: String,
    /// The file's full path.
    pub path: String,
    /// The project's ID (hex).
    pub project: String,
    /// When it was last changed on this computer, or first opened here, milliseconds since the epoch.
    pub worked_ms: u64,
    pub pages: usize,
    /// Errors and warnings when its file last had everything here; `None` until they were counted.
    pub checks: Option<(usize, usize)>,
    /// The number and title of the page it was left on.
    pub page: String,
    /// Its project number and customer.
    pub number: String,
    pub customer: String,
    /// The last revision issued, empty when none was; `None` until the project was open here.
    pub revision: Option<String>,
    /// It stays at the top of the list.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub star: bool,
}

impl Recent {
    /// Whether it is the file at `path`.
    pub fn is_at(&self, path: &str) -> bool {
        self.path.eq_ignore_ascii_case(path)
    }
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

    /// The entry of the file at `path` in Home's list.
    pub fn recent_at(&mut self, path: &str) -> Option<&mut Recent> {
        self.recent.iter_mut().find(|r| r.is_at(path))
    }

    /// Put `r` in Home's list in place of the entry of the same file. The paths of those that go for it.
    pub fn note_recent(&mut self, r: Recent) -> Vec<String> {
        self.recent.retain(|x| !x.is_at(&r.path));
        self.recent.push(r);
        self.cap_recent()
    }

    /// The newest first, at most [`MAX_RECENT`] of them.
    fn cap_recent(&mut self) -> Vec<String> {
        self.recent.sort_by_key(|r| std::cmp::Reverse(r.worked_ms));
        let mut gone = Vec::new();
        while self.recent.len() > MAX_RECENT
            && let Some(i) = self.recent.iter().rposition(|r| !r.star)
        {
            gone.push(self.recent.remove(i).path);
        }
        gone
    }

    /// Keep the [`MAX_PROJECTS`] most recently opened projects and [`MAX_PAGES`] pages each.
    fn cap(&mut self) {
        self.cap_recent();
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

/// How the PLC workspace's panels are arranged, as the person left them: the order of Node, Slots and
/// Channels (0, 1, 2) and of the Network view's Topology and Nodes (3, 4), which are folded, and whether
/// the slots lie in two rows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlcPanels {
    pub order: [usize; 3],
    pub net_order: [usize; 2],
    pub folded: [bool; 5],
    pub two_rows: bool,
}

impl Default for PlcPanels {
    fn default() -> Self {
        Self { order: [0, 1, 2], net_order: [3, 4], folded: [false; 5], two_rows: false }
    }
}

impl PlcPanels {
    /// This arrangement, or the default when a stored one does not name each panel once.
    pub fn checked(self) -> Self {
        let each_once = |have: &[usize], want: &[usize]| want.iter().all(|w| have.iter().filter(|h| *h == w).count() == 1);
        if each_once(&self.order, &[0, 1, 2]) && each_once(&self.net_order, &[3, 4]) { self } else { Self::default() }
    }
}

/// How a list longer than its room is shown: pages with a page bar, or one scrolling column.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LongLists {
    #[default]
    Pages,
    Scroll,
}

impl LongLists {
    pub const ALL: [LongLists; 2] = [LongLists::Pages, LongLists::Scroll];

    /// The word `ui.longlists` takes.
    pub fn word(self) -> &'static str {
        match self {
            LongLists::Pages => "pages",
            LongLists::Scroll => "scroll",
        }
    }

    /// `pages` or `scroll` (any case).
    pub fn parse(w: &str) -> Option<LongLists> {
        Self::ALL.into_iter().find(|s| s.word().eq_ignore_ascii_case(w.trim()))
    }

    /// Its name in Settings ▸ Appearance.
    pub fn name(self) -> &'static str {
        match self {
            LongLists::Pages => tr!("developer.debugger.pages"),
            LongLists::Scroll => tr!("settings.appearance.lists_scroll"),
        }
    }

    /// The widgets' own value of it.
    pub fn widget(self) -> ecad_widgets::paging::LongLists {
        match self {
            LongLists::Pages => ecad_widgets::paging::LongLists::Pages,
            LongLists::Scroll => ecad_widgets::paging::LongLists::Scroll,
        }
    }
}

/// Where Settings opens: at the everyday settings, or at the section used last (the everyday settings the first time).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SettingsOpens {
    Everyday,
    #[default]
    LastUsed,
}

impl SettingsOpens {
    pub const ALL: [SettingsOpens; 2] = [SettingsOpens::Everyday, SettingsOpens::LastUsed];

    /// The word `ui.settingsopens` takes.
    pub fn word(self) -> &'static str {
        match self {
            SettingsOpens::Everyday => "everyday",
            SettingsOpens::LastUsed => "last",
        }
    }

    /// `everyday` or `last` (any case).
    pub fn parse(w: &str) -> Option<SettingsOpens> {
        Self::ALL.into_iter().find(|s| s.word().eq_ignore_ascii_case(w.trim()))
    }

    /// Its name in Settings ▸ Appearance.
    pub fn name(self) -> &'static str {
        match self {
            SettingsOpens::Everyday => tr!("settings.appearance.opens_everyday"),
            SettingsOpens::LastUsed => tr!("settings.appearance.opens_last_used"),
        }
    }
}
