//! The action table: where a person finds each
//! command. A command (`CommandSpec`, in ecad-engine's engine) says **what** happens; an [`Action`]
//! says where it appears: in a tool group's flyout, in fixed slots of an object kind's wheel, on a
//! key, and under which words Ctrl+Space finds it. Nothing here defines a command: every action runs
//! a registered command by id (or, for the few things only the window does, such as showing a
//! row, names [`Params::App`]); a test checks every id is registered and every user-visible ECAD
//! command appears in an action or in [`PROGRAMMATIC_ONLY`].
//!
//! Each subject has a file of its own: its rows, and its commands that no action shows. This file has what they are made
//! of, joins them in table order and looks actions up.
//!
//! # Semantics
//! - **Tool groups** (Select, Draw, Text | Device, Terminal, PLC | Wire, Cable |
//!   Location; on a panel layout page Select, Draw, Text | Device, Rail, Trunking | Cut-out,
//!   Dimension) are the actions with a `group`, in flyout order: tools and window actions (a view or
//!   a dialog). A group with a key (V D T W C) picks its
//!   last-used tool and steps.
//! - **The wheel** of a kind is the actions naming that kind in `wheel`, at their slot. Slots mean
//!   the same on every wheel: [`Slot::Top`] edits the object's tag, number, name or text, [`Slot::Right`] goes to what
//!   it relates to, [`Slot::BottomRight`] shows its row, [`Slot::Bottom`] opens its Properties,
//!   [`Slot::BottomLeft`] deletes it (a text the project makes is hidden there) and [`Slot::Left`] moves it: Scoot, or Move
//!   on a panel. [`Slot::TopRight`] and [`Slot::TopLeft`] are the object's own. What more there is goes in the list beside a
//!   slot ([`ALSO`]). An empty slot stays empty.
//! - **Keys** act on the selection while the pointer is over the page and nothing prompts; no
//!   two actions share one.
//! - **MCP** keeps exposing commands, not actions: this table adds nothing an agent needs.
//!
//! This module is data and pure functions: no UI toolkit, no project reads.

mod agent;
mod cables;
mod calculations;
mod checks;
mod devices;
mod draw;
mod edit;
mod history;
mod library;
mod numbering;
mod pages;
mod panels;
mod plc;
mod references;
mod release;
mod reports;
mod settings;
mod simulation;
mod single_line;
mod terminals;
mod wires;

use ecad_electrical::panel::commands::LookOrNone;
use ecad_model::objects::panel_labels::LabelShows;
use ecad_text_macros::tr;
use ecad_widgets::Icon;

use ecad_electrical::wires::commands::label_form::FormWord;
use ecad_engine::cables::commands::ViewParam;
use ecad_engine::pointer::kind::Target;

/// A wheel slot, clockwise from the top.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Slot {
    Top,
    TopRight,
    Right,
    BottomRight,
    Bottom,
    BottomLeft,
    Left,
    TopLeft,
}

impl Slot {
    /// The eight slots, clockwise from the top.
    pub const ALL: [Slot; 8] = [Slot::Top, Slot::TopRight, Slot::Right, Slot::BottomRight, Slot::Bottom, Slot::BottomLeft, Slot::Left, Slot::TopLeft];

    /// Its index in [`Slot::ALL`] (clockwise from the top).
    pub fn index(self) -> usize {
        Slot::ALL.iter().position(|s| *s == self).unwrap_or(0)
    }
}

/// The tool groups of the Draw workspace, in strip order. Dividers sit
/// between Text and Device, PLC and Wire, and Cable and Location.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ToolGroup {
    Select,
    Draw,
    Text,
    /// Place a symbol or a connector.
    Device,
    TerminalBlock,
    Plc,
    /// Wire, bridge and continuation.
    Wire,
    Cable,
    /// The function and location box, and a device's or a PLC's outline.
    Location,
    /// A panel layout page's Device group: place footprints.
    PanelDevice,
    /// A DIN rail run, by profile.
    Rail,
    /// A trunking run, by type.
    Trunking,
    /// A cut-out in the plate or door.
    CutOut,
    /// A dimension between two anchors.
    Dimension,
    /// The edit tools of the ribbon's Modify list; on no strip.
    Modify,
}

impl ToolGroup {
    pub const ALL: [ToolGroup; 15] = [
        ToolGroup::Select,
        ToolGroup::Draw,
        ToolGroup::Text,
        ToolGroup::Device,
        ToolGroup::TerminalBlock,
        ToolGroup::Plc,
        ToolGroup::Wire,
        ToolGroup::Cable,
        ToolGroup::Location,
        ToolGroup::PanelDevice,
        ToolGroup::Rail,
        ToolGroup::Trunking,
        ToolGroup::CutOut,
        ToolGroup::Dimension,
        ToolGroup::Modify,
    ];

    /// Whether it is on the strip of a panel layout page (`panel`) or of any other page: Select, Draw and
    /// Text are on both.
    pub fn on_strip(self, panel: bool) -> bool {
        match self {
            ToolGroup::Select | ToolGroup::Draw | ToolGroup::Text => true,
            ToolGroup::PanelDevice | ToolGroup::Rail | ToolGroup::Trunking | ToolGroup::CutOut | ToolGroup::Dimension => panel,
            ToolGroup::Device | ToolGroup::TerminalBlock | ToolGroup::Plc | ToolGroup::Wire | ToolGroup::Cable | ToolGroup::Location => !panel,
            ToolGroup::Modify => false,
        }
    }

    /// Its key, if it keeps one. Only some groups keep a key
    /// (Select V, Draw D, Text T, Wire W, Cable C); Device, Terminal, PLC and Location have none
    /// (P goes back to the Symbol library while placing).
    pub const fn letter(self) -> Option<char> {
        match self {
            ToolGroup::Select => Some('V'),
            ToolGroup::Draw => Some('D'),
            ToolGroup::Text => Some('T'),
            ToolGroup::Wire => Some('W'),
            ToolGroup::Cable => Some('C'),
            ToolGroup::Device
            | ToolGroup::TerminalBlock
            | ToolGroup::Plc
            | ToolGroup::Location
            | ToolGroup::PanelDevice
            | ToolGroup::Rail
            | ToolGroup::Trunking
            | ToolGroup::CutOut
            | ToolGroup::Dimension
            | ToolGroup::Modify => None,
        }
    }

    /// Its name, the label under its button.
    pub const fn name(self) -> &'static str {
        match self {
            ToolGroup::Select => "Select",
            ToolGroup::Draw => "Draw",
            ToolGroup::Text => "Text",
            ToolGroup::Device => "Device",
            ToolGroup::TerminalBlock => "Terminal",
            ToolGroup::Plc => "PLC",
            ToolGroup::Wire => "Wire",
            ToolGroup::Cable => "Cable",
            ToolGroup::Location => "Location",
            ToolGroup::PanelDevice => "Device",
            ToolGroup::Rail => "Rail",
            ToolGroup::Trunking => "Trunking",
            ToolGroup::CutOut => "Cut-out",
            ToolGroup::Dimension => "Dimension",
            ToolGroup::Modify => "Modify",
        }
    }

    /// Its icon on the strip.
    pub const fn icon(self) -> Icon {
        match self {
            ToolGroup::Select => Icon::Select,
            ToolGroup::Draw => Icon::Pencil,
            ToolGroup::Text => Icon::Text,
            ToolGroup::Device => Icon::Pin,
            ToolGroup::TerminalBlock => Icon::TerminalBlockPin,
            ToolGroup::Plc => Icon::Plc,
            ToolGroup::Wire => Icon::WireBend,
            ToolGroup::Cable => Icon::CableBundle,
            ToolGroup::Location => Icon::LocationBox,
            ToolGroup::PanelDevice => Icon::Pin,
            ToolGroup::Rail => Icon::Line,
            ToolGroup::Trunking => Icon::Rectangle,
            ToolGroup::CutOut => Icon::Circle,
            ToolGroup::Dimension => Icon::Polyline,
            ToolGroup::Modify => Icon::Edit,
        }
    }

    /// Whether a divider follows it on the strip.
    pub const fn divider_after(self) -> bool {
        matches!(self, ToolGroup::Text | ToolGroup::Plc | ToolGroup::Cable | ToolGroup::Trunking)
    }

    /// The note at the foot of its flyout, if it has one.
    pub const fn note(self) -> Option<&'static str> {
        match self {
            ToolGroup::TerminalBlock => Some("Full strip view, levels and parts"),
            ToolGroup::Location => Some("A box gives everything inside it its location or function. Properties then reads \"from box\"."),
            ToolGroup::Plc => Some("Nodes, slots and their channels"),
            ToolGroup::Select
            | ToolGroup::Draw
            | ToolGroup::Text
            | ToolGroup::Device
            | ToolGroup::Wire
            | ToolGroup::Cable
            | ToolGroup::PanelDevice
            | ToolGroup::Rail
            | ToolGroup::Trunking
            | ToolGroup::CutOut
            | ToolGroup::Dimension
            | ToolGroup::Modify => None,
        }
    }

    /// The action of the button beside its note (Terminal: the Terminal manager), if any. It is
    /// not one of [`ToolGroup::tools`].
    pub fn link(self) -> Option<&'static Action> {
        match self {
            ToolGroup::TerminalBlock => find("terminal_block.manager"),
            _ => None,
        }
    }

    /// Its tools, in flyout order.
    pub fn tools(self) -> Vec<&'static Action> {
        let mut v: Vec<&Action> = ACTIONS.iter().filter(|a| a.group.is_some_and(|(g, _)| g == self)).collect();
        v.sort_by_key(|a| a.group.map_or(0, |(_, i)| i));
        v
    }
}

/// A key an action is on. Ctrl is Cmd on macOS.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Key {
    Delete,
    F2,
    R,
    X,
    CtrlC,
    CtrlV,
    CtrlD,
    CtrlZ,
    CtrlY,
}

impl Key {
    /// Its binding id ([`crate::shell::keymap`]), whose chords a key cap shows.
    pub const fn bind_id(self) -> &'static str {
        match self {
            Key::Delete => "action.delete",
            Key::F2 => "action.edit_tag",
            Key::R => "action.rotate",
            Key::X => "action.mirror",
            Key::CtrlC => "action.copy",
            Key::CtrlV => "action.paste",
            Key::CtrlD => "action.duplicate",
            Key::CtrlZ => "action.undo",
            Key::CtrlY => "action.redo",
        }
    }
}

/// Which id of the object an [`Params::Id`] action passes, and under which JSON key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IdOf {
    /// `{"device": id}`.
    Device,
    /// `{"slot": id}`: the PLC slot.
    Slot,
    /// `{"wire": id}`.
    Wire,
    /// `{"cable": id}`.
    Cable,
    /// `{"source": representation id}` (a reference's go-to).
    Source,
    /// `{"representation": id}`: the symbol itself.
    Representation,
    /// `{"wires": [id]}`.
    Conductors,
    /// Whichever of component, conductor or cable the object is (`ecaddelete`).
    Electrical,
    /// `{"wire": id, "end": "A"|"B"}`.
    End,
    /// `{"jumper_bar": {"strip": id, "n": number}, "shown": false}`: the jumper bar whose line was clicked.
    HideJumperBar,
    /// `{"kind": "wire_label", "route": id, "at": [x, y], "another": true}`: a copy of the wire's number where the wheel opened.
    CopyNumber,
}

/// The one text a small box asks for ([`App::EditBox`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoxOf {
    /// The tag of the cable (`cableedit`).
    CableTag,
    /// The cable the picked wires go in: the tag of one there is, or of a new one (`cableadd`).
    IntoCable,
    /// The label of the terminal (`terminalblocklabel`).
    TerminalLabel,
    /// The tag of the device (`setprop`).
    DeviceTag,
    /// The length of the rail, or of the run of trunking (`rail`, `trunking`).
    PanelLength,
    /// The size of the cut-out (`cutout`).
    PanelSize,
    /// The name of the reference, which it has in common with its other ends (`setprop`).
    ReferenceName,
}

/// What the window itself does for an [`Params::App`] action.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum App {
    /// A command of Devices \u{25b8} Structure on the entry picked there.
    Structure(crate::commands::ribbon::StructureRun),
    /// A Panels ribbon button, on the panel shown or picked.
    Panels(crate::commands::ribbon::PanelsRun),
    /// Ask whether to delete the enclosure of the page shown, or the one picked in Panels.
    DeleteEnclosure,
    /// Back to selecting: end the running command.
    Select,
    /// Select the object and show the right panel (the inspector).
    Properties,
    /// Go to the device's next symbol on another page (its contacts or coil).
    GotoOther,
    /// Go to the other picture: from a single-line page to the schematic, or back.
    OtherPicture,
    /// Lock the symbols in place, or unlock them (`locksymbols {symbols, locked}`).
    Lock(bool),
    /// Ask for one text of the object in a small box, the text it has picked to type over.
    EditBox(BoxOf),
    /// Devices, with the device's row picked.
    DeviceRow,
    /// Wiring ▸ Wires, with the wire's row picked.
    WireRow,
    /// Terminals, with the plan of the terminal's strip.
    TerminalStripPlan,
    /// The same, with the terminal's row picked.
    TerminalStripRow,
    /// Whether this terminal gives the wires after it a new number, or one number goes through it.
    NewNumberAfter(bool),
    /// Close up the devices on the rail the device stands on (`closeup {item}`).
    CloseUp,
    /// The Parts list, with the row of the part of the rail, the trunking or the fitted plate.
    PartRow,
    /// The page that is the fitted plate's drilling drawing, made first when it has none.
    DrillingDrawing,
    /// Show the device's tag or BOM ref on the panel, or take it off (`panellabel`).
    PanelLabel(crate::commands::ribbon::LabelRun),
    /// The row of what a reference is of: its cable, its potential, or the device it is beside.
    ReferenceRow,
    /// Swap which clamps the wires of the terminal clicked land on.
    SwapTerminal,
    /// Wiring ▸ Cables, with the cable's row picked.
    CableRow,
    /// Select every drawn wire of the wire's net on this page.
    ShowNet,
    /// Make the selected lines' wires the runs of a new busbar (`busbar {wires}`).
    MakeBusbar,
    /// Go to the cable's reference on another page.
    CableReference,
    /// Preview a reference's other end without leaving the page.
    PreviewReference,
    /// Edit a text: a tag in Device Properties, a wire label in Fix number, free text in place.
    EditText,
    /// Clear the selection and show the page's properties in the right panel.
    PageProperties,
    /// The Pages tab with the page's row.
    PageRow,
    /// The list a report page is made from, at the row of the line picked.
    LineRow,
    /// The Print window, on the page shown.
    Print,
    /// Show the page.
    OpenPage,
    /// A new page after this one (the Pages tab's New page).
    NewPage,
    /// Rename the page (the Pages tab's rename).
    RenamePage,
    DuplicatePage,
    /// Preview the page without leaving the one shown.
    PreviewPage,
    /// A new folder beside the page's row.
    NewFolder,
    /// Open the symbol search (Place ▸ Symbol's finder).
    FindSymbol,
    /// The Renumber dialog (devices; wires; finalising).
    Renumber,
    RenumberWires,
    /// Find and replace in the notes and texts on the pages.
    FindText,
    /// Number the wires that have no number (`renumberwires`) at once, as one undoable step.
    NumberWires(WireRun),
    /// Keep the numbers of the wires picked as they are through a renumber (`true`), or let them go (`fixwirenumbers`).
    FixWires(bool),
    /// Draw the numbers of the wires picked so (`wirelabelform`); none: above where one is inline now, and inline where
    /// it is above.
    NumberForm(Option<FormWord>),
    /// Ask whose numbers to take off, and whether the fixed ones go too.
    TakeNumbersOff,
    Finalise,
    /// Type a connector pin's new name in a box.
    RenamePin,
    /// Choose a DXF for the page shown as its background; where paths are typed, as [`App::Template`].
    Background,
    /// Open the Text panel's command field with a template for the object (no form exists yet).
    Template,
    /// Library ▸ the symbol builder, empty.
    NewSymbol,
    /// The builder on the version a placed symbol shows.
    EditSymbol,
    /// The builder from the selected plain geometry, or a drawn device's drawing.
    MakeSymbol,
    /// Bring a placed symbol to its newest version (`symbolupdate`), with the review in
    /// the drawer when it would clash.
    UpdateSymbol,
    /// Bring the project's built-in symbols up to the library's current versions (`starterupdate`).
    UpdateStarters,
    /// Project ▸ PLC (the node overview).
    PlcNodes,
    /// Open the Agent panel (`ui.agentpanel on`).
    AgentPanel,
    /// A button of Simulation, from any workspace.
    Simulation(crate::commands::ribbon::SimulationRun),
}

/// Which wires [`App::NumberWires`] numbers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WireRun {
    /// The wires picked, or with none picked every wire of the project.
    Unnumbered,
    /// The wires of the page shown.
    Page,
}

/// How an action runs its command on the object (or the selection).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Params {
    /// Start the command's prompts (a tool).
    Start,
    /// Start the command's prompts and type these answers at its first prompts (a flyout item that is one
    /// choice of the tool: Rail ▸ TS35 × 15 types `PRofile` and `ts35x15`), then give it the object a wheel opened on.
    StartWith(&'static [&'static str]),
    /// Start the command's prompts, then give it the point the wheel opened at as the click that
    /// picks the object (the form then asks for what else it needs).
    StartAt,
    /// Select the object's drawn handles (the selection, for a key), then start the command, which
    /// takes the selection first.
    Selected,
    /// [`Params::Selected`], and tell the command this word at once, so it asks for nothing more.
    SelectedWith(&'static str),
    /// Run the JSON form now with the object's id: one transaction.
    Id(IdOf),
    /// Run the JSON form now with the object's id, as [`Params::Id`] does; the slot's list beside it offers what the id
    /// can be joined to, and a choice there completes the form.
    IdOrChoose(IdOf, Choices),
    /// Run the JSON form now with `{"at": [x, y]}`, the point the wheel opened at.
    At,
    /// A short list of up to eight choices ([`Choices`]); the choice completes the JSON form.
    Choose(Choices),
    /// Run `cableview` now on the object's cable with this view: one recorded edit when its form (slash or text)
    /// changes.
    CableView(ViewParam),
    /// Done by the window ([`App`]); `command` names what it reads, if anything.
    App(App),
}

/// A slot's list (one list, never a second wheel; a long one scrolls).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Choices {
    /// The project's potentials (`potential {wire, value}`), and "None".
    Potentials,
    /// The eight places beside a symbol a tag or label can go (`textplace {anchor}`).
    Anchors,
    /// The symbols a continuation arrow can be drawn with (`setprop {aids, key: symbol}`).
    ArrowHeads,
    /// How a cable is drawn: traditional, fan, or as text (`cableview {cable, view}`).
    CableViews,
    /// The project's cables, each with its type and spare cores (`cableadd {wires, cable}`).
    Cables,
}

/// Most choices a slot's list shows.
pub const MAX_CHOICES: usize = 8;

/// Whether an action can run now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Enabled {
    Ok,
    /// Greyed, in place: why, and the next step offered (an action id), if any.
    Greyed {
        why: String,
        next: Option<&'static str>,
    },
}

/// What `enabled` reads: the object, and whether the project takes writes.
#[derive(Debug, Clone, Copy)]
pub struct Context<'a> {
    pub target: Option<&'a Target>,
    /// The project is open for writing (not read only, no revision shown).
    pub writable: bool,
}

/// One action.
#[derive(Clone, Copy)]
pub struct Action {
    /// Stable id: `wire.editnumber`.
    pub id: &'static str,
    /// The command it runs (a registered command id); empty only for an [`Params::App`] action
    /// that reads no command.
    pub command: &'static str,
    pub params: Params,
    pub label: &'static str,
    pub icon: Icon,
    /// Tool group and order in its flyout.
    pub group: Option<(ToolGroup, u8)>,
    /// Its fixed slots, per kind.
    pub wheel: &'static [(ObjectKind, Slot)],
    pub key: Option<Key>,
    /// Extra words Ctrl+Space finds it by (with the label).
    pub search: &'static [&'static str],
    /// Whether Ctrl+Space lists it (Undo and Redo are keys only).
    pub searchable: bool,
    pub enabled: fn(&Context) -> Enabled,
}

impl std::fmt::Debug for Action {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct(tr!("commands.actions.action")).field("id", &self.id).field("command", &self.command).finish_non_exhaustive()
    }
}

impl Action {
    /// Whether it changes the project (a read, a go-to or a view change does not).
    pub fn writes(&self) -> bool {
        !matches!(self.params, Params::App(_)) && !READS.contains(&self.command)
    }

    /// Whether it does anything on a panel layout page (`panel`) or on any other page.
    pub fn is_for_page(&self, panel: bool) -> bool {
        match self.group {
            Some((g, _)) if g != ToolGroup::Modify => g.on_strip(panel),
            _ => !(if panel { ON_DRAWN_PAGES } else { ON_PANEL_PAGES }).contains(&self.id),
        }
    }

    /// Whether it starts a tool that keeps prompting ([`Params::Start`]).
    pub fn is_tool(&self) -> bool {
        matches!(self.params, Params::Start | Params::StartWith(_))
    }

    /// Whether Ctrl+Space finds it for `query` (every word of the query in its label or search words,
    /// case-insensitive).
    pub fn matches(&self, query: &str) -> bool {
        if !self.searchable {
            return false;
        }
        let hay = format!("{} {} {}", self.label, self.search.join(" "), self.command).to_lowercase();
        let words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
        !words.is_empty() && words.iter().all(|w| hay.contains(w.as_str()))
    }
}

/// Commands that change nothing in the project (reads, views and go-tos).
const READS: &[&str] = &["dist", "area", "cableview", "refgoto", "cablegoto", "net", "contacts", "symbols", "stripplan"];

/// Actions in no tool group that are about symbols, wires and cables: for every page but a panel layout page.
const ON_DRAWN_PAGES: &[&str] = &[
    "device.linksymbols",
    "terminal_block.accessorytool",
    "wire.busbar",
    "wire.jointool",
    "wire.connecttool",
    "wire.disconnecttool",
    "wire.editnumber",
    "wire.numberagain",
    "wire.turnnumber",
    "wire.takeoffcable",
    "numbering.wires.page",
    "point.notused",
    "reference.gototool",
    "cable.viewtool",
    "cable.astext",
    "cable.asslash",
    "cable.corestool",
    "cable.jointool",
    "cable.add",
    "text.aligntool",
    "symbol.lock",
    "symbol.unlock",
    "edit.scoot",
    "edit.grab",
];

/// Actions in no tool group that are about what stands on a panel: for a panel layout page only.
const ON_PANEL_PAGES: &[&str] = &[
    "panel.fitted_plate",
    "panel.busbar",
    "panel.note",
    "panel.move",
    "panel.copy",
    "panel.array",
    "panel.rotate",
    "footprint.closeup",
    "footprint.goto",
];

/// The project is read only.
pub const READ_ONLY: &str = "The project is read only.";

fn ok(_: &Context) -> Enabled {
    Enabled::Ok
}

/// Writes need a writable project.
fn write(c: &Context) -> Enabled {
    if c.writable { Enabled::Ok } else { Enabled::Greyed { why: crate::text::label(READ_ONLY).into(), next: None } }
}

/// A cable's reference is part of its flag, so it does not move on its own.
fn movable(c: &Context) -> Enabled {
    match c.target {
        Some(t) if t.kind == ObjectKind::Reference && t.cable.is_some() => {
            Enabled::Greyed { why: tr!("commands.actions.cable_reference_moves_with_flag").into(), next: None }
        }
        _ => write(c),
    }
}

/// Only a PLC slot is flipped.
fn on_plc_slot(c: &Context) -> Enabled {
    match c.target {
        Some(t) if t.plc_slot => write(c),
        _ => Enabled::Greyed { why: tr!("commands.actions.not_a_plc_slot").into(), next: None },
    }
}

/// Only a continuation arrow has a head.
fn on_arrow(c: &Context) -> Enabled {
    match c.target {
        Some(t) if t.arrow.is_none() => Enabled::Greyed { why: tr!("commands.actions.not_an_arrow").into(), next: None },
        _ => write(c),
    }
}

/// Only free text is deleted here; generated text is hidden instead.
fn delete_text(c: &Context) -> Enabled {
    match c.target {
        Some(t) if t.kind == ObjectKind::Text && !t.free_text => {
            Enabled::Greyed { why: tr!("commands.actions.name_is_generated_hide_it_instead", name = t.name.to_string()), next: Some("text.hide") }
        }
        _ => write(c),
    }
}

/// A device has other symbols to go to.
fn has_other(c: &Context) -> Enabled {
    match c.target {
        Some(t) if t.others == 0 => {
            Enabled::Greyed { why: tr!("commands.actions.name_has_no_symbol_on_another", name = t.name.to_string()), next: Some("place.symbol") }
        }
        _ => Enabled::Ok,
    }
}

/// A cable has a reference to go to.
fn has_reference(c: &Context) -> Enabled {
    match c.target {
        Some(t) if t.others == 0 => {
            Enabled::Greyed { why: tr!("commands.actions.name_has_no_reference_to_another", name = t.name.to_string()), next: Some("reference.add") }
        }
        _ => Enabled::Ok,
    }
}

const fn tool(
    id: &'static str, command: &'static str, label: &'static str, icon: Icon, group: ToolGroup, order: u8, search: &'static [&'static str],
) -> Action {
    Action {
        id,
        command,
        params: Params::Start,
        label,
        icon,
        group: Some((group, order)),
        wheel: &[],
        key: None,
        search,
        searchable: true,
        enabled: write,
    }
}

/// A flyout item that is a window action or a template rather than a tool that prompts.
#[allow(clippy::too_many_arguments)]
const fn group_app(
    id: &'static str, command: &'static str, app: App, label: &'static str, icon: Icon, group: Option<(ToolGroup, u8)>,
    search: &'static [&'static str], enabled: fn(&Context) -> Enabled,
) -> Action {
    Action { id, command, params: Params::App(app), label, icon, group, wheel: &[], key: None, search, searchable: true, enabled }
}

/// A flyout item that is one choice of a tool: the tool started with `answers` typed at its first prompts.
#[allow(clippy::too_many_arguments)]
const fn with(
    id: &'static str, command: &'static str, answers: &'static [&'static str], label: &'static str, icon: Icon, group: ToolGroup, order: u8,
    search: &'static [&'static str],
) -> Action {
    Action { params: Params::StartWith(answers), ..tool(id, command, label, icon, group, order, search) }
}

const fn slot(
    id: &'static str, command: &'static str, params: Params, label: &'static str, icon: Icon, wheel: &'static [(ObjectKind, Slot)],
    enabled: fn(&Context) -> Enabled,
) -> Action {
    Action { id, command, params, label, icon, group: None, wheel, key: None, search: &[], searchable: true, enabled }
}

/// Show a device's tag or BOM ref on a panel, or take it off.
const fn panel_label(id: &'static str, label: &'static str, shows: LabelShows, look: LookOrNone) -> Action {
    let run = App::PanelLabel(crate::commands::ribbon::LabelRun::Look(shows, look));
    Action { searchable: false, ..slot(id, "panellabel", Params::App(run), label, Icon::TextSlot, &[], write) }
}

use ObjectKind as K;
use Slot as S;
use ecad_electrical::devices::kinds::ObjectKind;

/// The table's parts, in the order Ctrl+Space lists them. A subject whose rows stand in several places has a part for each;
/// a new row goes in a part of its subject's file, and a new subject adds its part here.
const ACTION_PARTS: &[&[Action]] = &[
    edit::SELECT,
    wires::WIRE,
    devices::SYMBOL,
    terminals::TOOLS,
    agent::ACTIONS,
    plc::TOOLS,
    devices::CONNECTOR,
    wires::TOOLS,
    cables::TOOLS,
    single_line::ACTIONS,
    draw::TOOLS,
    devices::WHEEL,
    edit::SELECTION,
    wires::WHEEL,
    terminals::WHEEL,
    cables::WHEEL,
    draw::TEXT_WHEEL,
    references::WHEEL,
    pages::WHEEL,
    library::SYMBOLS,
    devices::SYMBOLS_AND_STRUCTURE,
    wires::BUSBAR,
    devices::OBJECT,
    wires::ENDS_AND_NUMBERS,
    devices::PIN,
    terminals::STRIP,
    cables::VIEW,
    devices::LINK,
    cables::CORES,
    draw::SHOW_TEXT,
    wires::COPY_NUMBER,
    draw::PLACE_TEXT,
    wires::ORDER,
    draw::HIDDEN_TEXT,
    devices::TOOLS,
    numbering::ACTIONS,
    plc::SLOT,
    panels::ACTIONS,
    plc::CHANNEL,
    panels::FROM_3D,
    simulation::ACTIONS,
];
static ACTION_ROWS: [Action; count(ACTION_PARTS)] = join(ACTION_PARTS);

/// Every action, in table order.
pub const ACTIONS: &[Action] = &ACTION_ROWS;

const fn search_only(
    id: &'static str, command: &'static str, params: Params, label: &'static str, icon: Icon, search: &'static [&'static str],
) -> Action {
    let enabled = match params {
        Params::App(App::FindSymbol | App::FindText) => ok,
        _ => write,
    };
    Action { id, command, params, label, icon, group: None, wheel: &[], key: None, search, searchable: true, enabled }
}

const PROGRAMMATIC_ONLY_PARTS: &[&[(&str, &str)]] = &[
    agent::PROGRAMMATIC_ONLY,
    cables::PROGRAMMATIC_ONLY,
    calculations::PROGRAMMATIC_ONLY,
    checks::PROGRAMMATIC_ONLY,
    devices::PROGRAMMATIC_ONLY,
    draw::PROGRAMMATIC_ONLY,
    history::PROGRAMMATIC_ONLY,
    library::PROGRAMMATIC_ONLY,
    pages::PROGRAMMATIC_ONLY,
    panels::PROGRAMMATIC_ONLY,
    plc::PROGRAMMATIC_ONLY,
    references::PROGRAMMATIC_ONLY,
    release::PROGRAMMATIC_ONLY,
    reports::PROGRAMMATIC_ONLY,
    settings::PROGRAMMATIC_ONLY,
    terminals::PROGRAMMATIC_ONLY,
    wires::PROGRAMMATIC_ONLY,
];
static PROGRAMMATIC_ONLY_ROWS: [(&str, &str); count(PROGRAMMATIC_ONLY_PARTS)] = join(PROGRAMMATIC_ONLY_PARTS);

/// ECAD commands no action shows, each with the reason (nothing is defined twice,
/// and nothing a person needs is reachable only by typing).
pub const PROGRAMMATIC_ONLY: &[(&str, &str)] = &PROGRAMMATIC_ONLY_ROWS;

/// How many rows the parts of a table have together.
const fn count<T>(parts: &[&[T]]) -> usize {
    let (mut n, mut part) = (0, 0);
    while part < parts.len() {
        n += parts[part].len();
        part += 1;
    }
    n
}

/// The rows of a table's parts, one after another, joined while compiling. The first part has a row.
const fn join<T: Copy, const N: usize>(parts: &[&[T]]) -> [T; N] {
    let mut rows = [parts[0][0]; N];
    let (mut n, mut part) = (0, 0);
    while part < parts.len() {
        let mut row = 0;
        while row < parts[part].len() {
            rows[n] = parts[part][row];
            n += 1;
            row += 1;
        }
        part += 1;
    }
    rows
}

/// The action with this id.
pub fn find(id: &str) -> Option<&'static Action> {
    ACTIONS.iter().find(|a| a.id == id)
}

/// The wheel of `kind`: the action in each of the eight slots (clockwise from the top), `None`
/// where the slot is empty. Nothing shifts to fill a gap.
pub fn wheel(kind: ObjectKind) -> [Option<&'static Action>; 8] {
    let mut out = [None; 8];
    for a in ACTIONS {
        for (k, s) in a.wheel {
            if *k == kind
                && let Some(slot) = out.get_mut(s.index())
                && slot.is_none()
            {
                *slot = Some(a);
            }
        }
    }
    out
}

/// What the list beside a slot offers, by the id of the slot's action: other things done to the same object. A click on the
/// slot runs its own action; the list opens when the pointer rests on it. A row that does not apply to the object is left out.
pub const ALSO: &[(&str, &[&str])] = &[
    ("edit.rotate", &["edit.mirror", "edit.mirror_y", "edit.duplicate", "symbol.lock", "symbol.unlock"]),
    ("plc.flip", &["edit.duplicate", "symbol.lock", "symbol.unlock"]),
    ("wire.editnumber", &["wire.fix", "wire.free", "wire.copynumberhere", "text.align"]),
    ("cable.edittag", &["cable.cores"]),
    ("wire.inline", &["wire.formassetting", "wire.numberagain", "text.aligntool"]),
    ("wire.above", &["wire.formassetting", "wire.numberagain", "text.aligntool"]),
    ("edit.scoot", &["edit.move", "edit.grab", "text.reset"]),
    ("text.scoot", &["text.move", "text.reset"]),
    ("edit.move", &["edit.scoot", "edit.grab"]),
    ("terminal_block.jumper", &["terminal_block.accessory"]),
    ("reference.addhere", &["cable.join"]),
    ("page.open", &["page.preview"]),
    ("footprint.edittag", &["footprint.showtag", "footprint.hidetag", "footprint.showbomref", "footprint.hidebomref"]),
    ("symbol.edit", ON_SYMBOL),
    ("symbol.make", ON_DRAWN),
];

const ON_SYMBOL: &[&str] = &["connector.renamepin", "device.mainsymbol", "device.linksymbols", "terminal_block.toposition"];
/// A device whose drawing is plain lines has no points until they are added.
const ON_DRAWN: &[&str] = &["component.addpoint", "device.mainsymbol"];

/// The wheel of `target`: its kind's ([`wheel`]), except that a device whose clicked
/// representation is a drawing offers Make symbol where a symbol offers Edit symbol, a PLC slot has Flip where
/// another device has Rotate, a jumper bar's line has Hide
/// jumper bar on its strip's wheel, and several wires have Make busbar and Inline where a
/// selection has Duplicate and Move (which keep their keys and their buttons). A wire's number has Inline where a
/// device's text has the places round its symbol. A location box has nothing of an arrow.
pub fn wheel_for(target: &Target) -> [Option<&'static Action>; 8] {
    let mut out = wheel(target.kind);
    if target.kind == ObjectKind::Device
        && target.drawn
        && let Some(slot) = out.get_mut(Slot::TopLeft.index())
        && slot.is_some_and(|a| a.id == "symbol.edit")
    {
        *slot = find("symbol.make");
    }
    if target.plc_slot
        && let Some(slot) = out.get_mut(Slot::TopRight.index())
        && slot.is_some_and(|a| a.id == "edit.rotate")
    {
        *slot = find("plc.flip");
    }
    let text = target.kind == ObjectKind::Text;
    let own: &[(Slot, Option<&str>)] = if target.jumper_bar.is_some() {
        // The line of the bar, which stands on no one terminal.
        &[
            (Slot::BottomLeft, Some("jumper.hide")),
            (Slot::Top, None),
            (Slot::TopRight, None),
            (Slot::BottomRight, None),
            (Slot::Left, None),
            (Slot::TopLeft, None),
        ]
    } else if target.wires {
        &[(Slot::Left, Some("wire.inline")), (Slot::TopLeft, Some("wire.busbar")), (Slot::TopRight, None)]
    } else if target.kind == ObjectKind::Aid && target.arrow.is_none() {
        &[
            (Slot::Left, Some("edit.move")),
            (Slot::Top, None),
            (Slot::TopRight, None),
            (Slot::Right, None),
            (Slot::BottomRight, None),
            (Slot::TopLeft, None),
        ]
    } else if text && target.free_text {
        // What a person typed on the page is deleted, not hidden.
        &[
            (Slot::BottomLeft, Some("edit.delete")),
            (Slot::Left, Some("edit.move")),
            (Slot::TopRight, None),
            (Slot::Right, None),
            (Slot::BottomRight, None),
            (Slot::TopLeft, None),
        ]
    } else if text && target.conductor.is_some() {
        // A wire's number is changed as from its wire.
        &[
            (Slot::Top, Some("wire.editnumber")),
            (Slot::TopRight, Some("wire.inline")),
            (Slot::Right, Some("wire.net")),
            (Slot::BottomRight, Some("wire.row")),
            (Slot::Left, Some("edit.scoot")),
        ]
    } else if text && target.component.is_none() {
        // The words of a location box: nothing of a device.
        &[(Slot::Right, None), (Slot::BottomRight, None)]
    } else if text {
        // A device's tag is its device's.
        &[(Slot::Top, Some("device.edittag"))]
    } else if target.kind == ObjectKind::Reference && target.cable.is_some() {
        &[(Slot::Top, Some("cable.edittag")), (Slot::TopLeft, None)]
    } else if target.kind == ObjectKind::Reference && target.arrow.is_none() {
        // A device's cross-reference stands beside its symbol.
        &[(Slot::Top, None), (Slot::BottomLeft, None), (Slot::Left, Some("text.scoot")), (Slot::TopLeft, Some("text.position"))]
    } else {
        &[]
    };
    for (at, id) in own {
        if let Some(slot) = out.get_mut(at.index()) {
            *slot = id.and_then(find);
        }
    }
    out
}

/// The action on `key`, if any.
pub(crate) fn on_key(key: Key) -> Option<&'static Action> {
    ACTIONS.iter().find(|a| a.key == Some(key))
}

/// Whether some action runs `command`.
pub fn covers(command: &str) -> bool {
    ACTIONS.iter().any(|a| a.command.eq_ignore_ascii_case(command))
}

/// The actions Ctrl+Space lists for `query`, at most `limit`, in table order.
pub fn search(query: &str, limit: usize) -> Vec<&'static Action> {
    ACTIONS.iter().filter(|a| a.matches(query)).take(limit).collect()
}
