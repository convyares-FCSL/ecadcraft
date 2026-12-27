//! The action table: where a person finds each
//! command. A command (`CommandSpec`, in ecad-engine's engine) says **what** happens; an [`Action`]
//! says where it appears: in a tool group's flyout, in fixed slots of an object kind's wheel, on a
//! key, and under which words Ctrl+Space finds it. Nothing here defines a command: every action runs
//! a registered command by id (or, for the few things only the window does, such as showing a
//! row, names [`Params::App`]); a test checks every id is registered and every user-visible ECAD
//! command appears in an action or in [`PROGRAMMATIC_ONLY`].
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

use ecad_electrical::panel::commands::LookOrNone;
use ecad_model::objects::panel_labels::LabelShows;
use ecad_text_macros::tr;
use ecad_widgets::Icon;

use ecad_electrical::wires::commands::label_form::FormWord;
use ecad_engine::cables::commands::ViewParam;
use ecad_engine::pointer::kind::Target;

use crate::commands::ribbon::PanelsRun;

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
    /// (P now reopens the symbol picker while placing).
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
    /// Place Symbol with its picker on the PLC slots.
    PlcSlot,
    /// Open the Agent panel (`ui.agentpanel on`).
    AgentPanel,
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

/// Every action, in table order.
pub const ACTIONS: &[Action] = &[
    // ---- Tool groups.
    Action {
        id: "select",
        command: "",
        params: Params::App(App::Select),
        label: "Select",
        icon: Icon::Select,
        group: Some((ToolGroup::Select, 0)),
        wheel: &[],
        key: None,
        search: &["pick", "pointer"],
        searchable: true,
        enabled: ok,
    },
    tool("wire.tool", "wire", "Wire", Icon::Wire, ToolGroup::Wire, 0, &["draw wire", "conductor"]),
    tool("place.symbol", "place", "Symbol", Icon::Place, ToolGroup::Device, 0, &["place symbol", "device", "coil", "contact"]),
    tool("place.terminal_block", "terminalblocks", "Terminal", Icon::TerminalBlockPin, ToolGroup::TerminalBlock, 0, &["place terminals", "strip"]),
    // The same tool: a line across wires puts one terminal on each wire it crosses.
    tool(
        "place.terminal_blocks",
        "terminalblocks",
        "Terminals across wires",
        Icon::TerminalBlock,
        ToolGroup::TerminalBlock,
        1,
        &["terminals", "across", "row of terminals"],
    ),
    tool(
        "terminal_block.jumper_bar",
        "jumperbar",
        "Draw a jumper bar",
        Icon::Connect,
        ToolGroup::TerminalBlock,
        2,
        &["jumper bar", "jumper", "terminal"],
    ),
    Action {
        params: Params::App(App::SwapTerminal),
        ..tool(
            "terminal_block.swap",
            "stripposition",
            "Swap top and bottom",
            Icon::Mirror,
            ToolGroup::TerminalBlock,
            3,
            &["swap", "turn over", "terminal", "clamp"],
        )
    },
    // The Terminals table, where a row is dragged to its place.
    group_app(
        "terminal_block.reorder",
        "",
        App::TerminalStripRow,
        "Reorder the strip…",
        Icon::Move,
        Some((ToolGroup::TerminalBlock, 4)),
        &["reorder", "strip", "drag"],
        ok,
    ),
    group_app(
        "terminal_block.renumber",
        "renumber",
        App::Renumber,
        "Renumber…",
        Icon::Number,
        Some((ToolGroup::TerminalBlock, 5)),
        &["renumber terminals"],
        ok,
    ),
    // The Terminal flyout's foot (not one of its tools): the Terminal manager, Project ▸ Terminals.
    group_app("terminal_block.manager", "", App::TerminalStripRow, "Terminal manager", Icon::ShowRow, None, &["terminal plan", "strips"], ok),
    // ---- PLC: the node overview, then the card commands through their templates, as Ctrl+Space
    // ran them before.
    // The Agent panel, found by Ctrl+Space.
    group_app("agent.panel", "", App::AgentPanel, "Agent panel", Icon::Agent, None, &["agent", "ai", "assistant"], ok),
    group_app("place.plc_slot", "place", App::PlcSlot, "PLC slot", Icon::Plc, Some((ToolGroup::Plc, 0)), &["plc", "card", "input", "output"], write),
    group_app("plc.nodes", "", App::PlcNodes, "PLC nodes and slots", Icon::Devices, Some((ToolGroup::Plc, 1)), &["plc", "rack", "racks"], ok),
    group_app("plc.page", "plcpage", App::Template, "Detail page…", Icon::NewPage, Some((ToolGroup::Plc, 2)), &["plc", "slot page", "detail"], write),
    // Place ▸ Connector; Device ▸ Connector.
    tool(
        "place.connector",
        "connector",
        "Connector",
        Icon::Connector,
        ToolGroup::Device,
        1,
        &["connector", "plug", "socket", "d-sub", "m12", "mated"],
    ),
    // ---- Wire.
    tool(
        "wire.multi",
        "multiwire",
        "Multi-wire",
        Icon::WireSet,
        ToolGroup::Wire,
        1,
        &["multiple wires", "several wires", "parallel", "bus", "three phase", "3 phase", "3P", "1P+N", "DC"],
    ),
    tool("wire.bridge", "bridge", "Bridge", Icon::Connect, ToolGroup::Wire, 2, &["wire between terminals"]),
    // One tool for a wire and a cable: it stands in both ribbon groups, and what is clicked says which.
    tool(
        "reference.add",
        "addreference",
        "Add reference",
        Icon::GoTo,
        ToolGroup::Wire,
        3,
        &["cross-reference", "continue", "continuation", "off-page", "cable from reference", "arrow", "other page", "to", "from"],
    ),
    tool(
        "wire.potentialline",
        "potentialline",
        "Potential",
        Icon::Line,
        ToolGroup::Wire,
        4,
        &["draw a potential", "rail", "supply line", "bus", "24V", "L1"],
    ),
    tool("wire.turn", "wireorder", "Turn", Icon::Rotate, ToolGroup::Wire, 5, &["wire order", "tee", "T", "which way a wire goes"]),
    tool("cable.slash", "cableslash", "Cable slash", Icon::Cable, ToolGroup::Cable, 0, &["new cable"]),
    // Drawn on a cable's cores: a twist or a screen (Twist / Screen at its prompt).
    tool("cable.mark", "cablemark", "Cable mark (twist or screen)", Icon::Cable, ToolGroup::Cable, 1, &["twisted pair", "twist", "screen", "shield"]),
    tool("draw.line", "line", "Line", Icon::Line, ToolGroup::Draw, 0, &["geometry"]),
    tool("draw.polyline", "pline", "Polyline", Icon::Polyline, ToolGroup::Draw, 1, &["geometry"]),
    tool("draw.rectangle", "rectang", "Rectangle", Icon::Rectangle, ToolGroup::Draw, 2, &["geometry"]),
    tool("draw.circle", "circle", "Circle", Icon::Circle, ToolGroup::Draw, 3, &["geometry"]),
    tool("draw.arc", "arc", "Arc", Icon::Arc, ToolGroup::Draw, 4, &["geometry"]),
    tool("draw.image", "placeimage", "Image", Icon::Image, ToolGroup::Draw, 5, &["picture", "photo", "logo"]),
    Action {
        params: Params::App(App::Background),
        ..tool("draw.background", "underlay", "Background", Icon::NewPage, ToolGroup::Draw, 6, &["background drawing", "dxf", "import dxf"])
    },
    tool(
        "box.location",
        "locationbox",
        "Function and location box",
        Icon::LocationBox,
        ToolGroup::Location,
        0,
        &["location box", "function box", "location", "function", "+", "="],
    ),
    tool(
        "box.outline",
        "deviceoutline",
        "Device or PLC outline",
        Icon::Box,
        ToolGroup::Location,
        1,
        &["device outline", "plc outline", "frame", "boundary", "dash-dot"],
    ),
    tool("text.text", "text", "Text", Icon::Text, ToolGroup::Text, 0, &["free text", "note", "several lines"]),
    Action {
        group: Some((ToolGroup::Text, 1)),
        ..search_only(
            "text.find",
            "replacetext",
            Params::App(App::FindText),
            "Find and replace",
            Icon::Search,
            &["search text", "notes", "replace words"],
        )
    },
    Action { enabled: ok, ..search_only("measure.distance", "dist", Params::Start, "Distance", Icon::Polyline, &["measure", "length", "how far"]) },
    Action { enabled: ok, ..search_only("measure.area", "area", Params::Start, "Area", Icon::Rectangle, &["measure", "size", "perimeter"]) },
    tool("text.cloud", "revcloud", "Revision cloud", Icon::Cloud, ToolGroup::Text, 2, &["revision"]),
    // ---- Device.
    // Beside Rotate or Flip, whichever the symbol does not have already.
    Action { search: &["fix in place"], ..slot("symbol.lock", "locksymbols", Params::App(App::Lock(true)), "Lock in place", Icon::Snap, &[], write) },
    slot("symbol.unlock", "locksymbols", Params::App(App::Lock(false)), "Unlock", Icon::Move, &[], write),
    slot("device.edittag", "deviceprops", Params::StartAt, "Edit tag", Icon::Edit, &[(K::Device, S::Top)], write),
    slot(
        "object.properties",
        "deviceprops",
        Params::App(App::Properties),
        "Properties",
        Icon::Properties,
        &[
            (K::Device, S::Bottom),
            (K::Text, S::Bottom),
            (K::Wire, S::Bottom),
            (K::WireEnd, S::Bottom),
            (K::Cable, S::Bottom),
            (K::TerminalBlock, S::Bottom),
            (K::Aid, S::Bottom),
            (K::Reference, S::Bottom),
            (K::SymbolLink, S::Bottom),
            (K::Footprint, S::Bottom),
            (K::PanelItem, S::Bottom),
            (K::Mixed, S::Bottom),
        ],
        ok,
    ),
    slot(
        "device.goto",
        "contacts",
        Params::App(App::GotoOther),
        "Go to contacts",
        Icon::GoTo,
        &[(K::Device, S::Right), (K::Text, S::Right)],
        has_other,
    ),
    slot(
        "device.row",
        "",
        Params::App(App::DeviceRow),
        "Show row",
        Icon::ShowRow,
        &[(K::Device, S::BottomRight), (K::Text, S::BottomRight), (K::Footprint, S::BottomRight)],
        ok,
    ),
    slot("device.delete", "devicedelete", Params::Id(IdOf::Device), "Delete device", Icon::Delete, &[(K::Device, S::BottomLeft)], write),
    // ---- On the selection (and on the wheels of the kinds they turn or copy).
    Action {
        id: "edit.duplicate",
        command: "copy",
        params: Params::Selected,
        label: "Duplicate",
        icon: Icon::Duplicate,
        group: None,
        wheel: &[(K::Mixed, S::TopLeft)],
        key: Some(Key::CtrlD),
        search: &["copy", "next free tag"],
        searchable: true,
        enabled: write,
    },
    Action {
        id: "edit.rotate",
        command: "rotate",
        params: Params::Selected,
        label: "Rotate",
        icon: Icon::Rotate,
        group: None,
        wheel: &[(K::Device, S::TopRight), (K::Mixed, S::TopRight)],
        key: Some(Key::R),
        search: &["turn"],
        searchable: true,
        enabled: write,
    },
    // On the wheel of a PLC slot where another device has Rotate ([`wheel_for`]).
    Action {
        enabled: on_plc_slot,
        ..search_only(
            "plc.flip",
            "plcflip",
            Params::Id(IdOf::Slot),
            "Flip",
            Icon::Mirror,
            &["plc", "card", "turn over", "upside down", "top", "bottom"],
        )
    },
    Action {
        id: "edit.mirror",
        command: "mirror",
        params: Params::SelectedWith("left_right"),
        label: "Mirror X",
        icon: Icon::Mirror,
        group: None,
        wheel: &[],
        key: Some(Key::X),
        search: &["flip", "left to right", "mirror x"],
        searchable: true,
        enabled: write,
    },
    Action {
        id: "edit.mirror_y",
        command: "mirror",
        params: Params::SelectedWith("top_bottom"),
        label: "Mirror Y",
        icon: Icon::Mirror,
        group: Some((ToolGroup::Modify, 0)),
        wheel: &[],
        key: None,
        search: &["flip", "upside down", "top to bottom"],
        searchable: true,
        enabled: write,
    },
    Action {
        id: "edit.mirror_line",
        command: "mirror",
        params: Params::Selected,
        label: "Mirror in a line",
        icon: Icon::Mirror,
        group: Some((ToolGroup::Modify, 1)),
        wheel: &[],
        key: None,
        search: &["flip", "axis"],
        searchable: true,
        enabled: write,
    },
    Action {
        id: "edit.grab",
        command: "grab",
        params: Params::Selected,
        label: "Grab",
        icon: Icon::Connect,
        group: None,
        wheel: &[],
        key: None,
        search: &["drag", "move with wires", "stretch"],
        searchable: true,
        enabled: write,
    },
    Action {
        id: "edit.move",
        command: "move",
        params: Params::Selected,
        label: "Move",
        icon: Icon::Move,
        group: None,
        wheel: &[(K::Mixed, S::Left)],
        key: None,
        search: &[],
        searchable: true,
        enabled: write,
    },
    Action {
        id: "edit.scoot",
        command: "scoot",
        params: Params::Selected,
        label: "Scoot",
        icon: Icon::ChevronsRight,
        group: None,
        wheel: &[(K::Device, S::Left), (K::Cable, S::Left), (K::TerminalBlock, S::Left), (K::Aid, S::Left), (K::Reference, S::Left)],
        key: None,
        search: &["slide", "along the wire", "nudge", "shift"],
        searchable: true,
        enabled: write,
    },
    // ---- The edit tools in the ribbon's Modify list.
    Action {
        id: "edit.trim",
        command: "trim",
        params: Params::Start,
        label: "Trim",
        icon: Icon::Disconnect,
        group: Some((ToolGroup::Modify, 2)),
        wheel: &[],
        key: None,
        search: &["cut", "shorten"],
        searchable: true,
        enabled: write,
    },
    Action {
        id: "edit.extend",
        command: "extend",
        params: Params::Start,
        label: "Extend",
        icon: Icon::Line,
        group: Some((ToolGroup::Modify, 3)),
        wheel: &[],
        key: None,
        search: &["lengthen", "to a line"],
        searchable: true,
        enabled: write,
    },
    Action {
        id: "edit.align_row",
        command: "lineup",
        params: Params::SelectedWith("Row"),
        label: "Align in a row",
        icon: Icon::TerminalBlock,
        group: Some((ToolGroup::Modify, 4)),
        wheel: &[],
        key: None,
        search: &["line up", "same height", "horizontal"],
        searchable: true,
        enabled: write,
    },
    Action {
        id: "edit.align_column",
        command: "lineup",
        params: Params::SelectedWith("Column"),
        label: "Align in a column",
        icon: Icon::TerminalBlockPin,
        group: Some((ToolGroup::Modify, 5)),
        wheel: &[],
        key: None,
        search: &["line up", "vertical"],
        searchable: true,
        enabled: write,
    },
    Action {
        id: "edit.array",
        command: "array",
        params: Params::Selected,
        label: "Array",
        icon: Icon::DeviceGrid,
        group: Some((ToolGroup::Modify, 6)),
        wheel: &[],
        key: None,
        search: &["copies", "rows and columns", "pattern", "circle"],
        searchable: true,
        enabled: write,
    },
    Action {
        id: "edit.match",
        command: "matchproperties",
        params: Params::Selected,
        label: "Match properties",
        icon: Icon::Properties,
        group: Some((ToolGroup::Modify, 7)),
        wheel: &[],
        key: None,
        search: &["copy colour", "copy size", "copy style", "matchprop"],
        searchable: true,
        enabled: write,
    },
    Action {
        id: "edit.tidywires",
        command: "tidywires",
        params: Params::Selected,
        label: "Tidy wires",
        icon: Icon::WireBend,
        group: Some((ToolGroup::Modify, 8)),
        wheel: &[],
        key: None,
        search: &["straighten", "clean", "reroute", "tidy the picked wires"],
        searchable: true,
        enabled: write,
    },
    Action {
        id: "edit.copy",
        command: "copyclip",
        params: Params::Selected,
        label: "Copy",
        icon: Icon::Duplicate,
        group: None,
        wheel: &[],
        key: Some(Key::CtrlC),
        search: &["clipboard"],
        searchable: true,
        enabled: ok,
    },
    Action {
        id: "edit.delete",
        command: "erase",
        params: Params::Selected,
        label: "Delete",
        icon: Icon::Delete,
        group: None,
        wheel: &[(K::Mixed, S::BottomLeft), (K::TerminalBlock, S::BottomLeft), (K::Aid, S::BottomLeft), (K::Reference, S::BottomLeft)],
        key: Some(Key::Delete),
        search: &["erase", "remove"],
        searchable: true,
        enabled: delete_text,
    },
    Action {
        id: "edit.paste",
        command: "pasteclip",
        params: Params::Start,
        label: "Paste",
        icon: Icon::Paste,
        group: None,
        wheel: &[(K::EmptyPage, S::TopLeft)],
        key: Some(Key::CtrlV),
        search: &["clipboard"],
        searchable: true,
        enabled: write,
    },
    Action {
        id: "edit.undo",
        command: "u",
        params: Params::Start,
        label: "Undo",
        icon: Icon::History,
        group: None,
        wheel: &[],
        key: Some(Key::CtrlZ),
        search: &[],
        searchable: false,
        enabled: ok,
    },
    Action {
        id: "edit.redo",
        command: "redo",
        params: Params::Start,
        label: "Redo",
        icon: Icon::History,
        group: None,
        wheel: &[],
        key: Some(Key::CtrlY),
        search: &[],
        searchable: false,
        enabled: ok,
    },
    Action {
        id: "edit.tag",
        command: "deviceprops",
        params: Params::Selected,
        label: "Edit the selected tag",
        icon: Icon::Edit,
        group: None,
        wheel: &[],
        key: Some(Key::F2),
        search: &["rename device", "device properties"],
        searchable: true,
        enabled: write,
    },
    // ---- Wire and wire end.
    Action {
        search: &["wire tag", "wire number", "change", "rename", "type"],
        ..slot("wire.editnumber", "wirenumber", Params::StartAt, "Edit number", Icon::Number, &[(K::Wire, S::Top)], write)
    },
    slot(
        "wire.addtocable",
        "cableadd",
        Params::IdOrChoose(IdOf::Conductors, Choices::Cables),
        "Add to cable",
        Icon::Cable,
        &[(K::Wire, S::TopRight)],
        write,
    ),
    slot("wire.row", "", Params::App(App::WireRow), "Show row", Icon::ShowRow, &[(K::Wire, S::BottomRight), (K::WireEnd, S::BottomRight)], ok),
    slot("wire.net", "net", Params::App(App::ShowNet), "Show net", Icon::GoTo, &[(K::Wire, S::Right), (K::WireEnd, S::Right)], ok),
    slot(
        "wire.delete",
        "ecaddelete",
        Params::Id(IdOf::Electrical),
        "Delete",
        Icon::Delete,
        &[(K::Wire, S::BottomLeft), (K::WireEnd, S::BottomLeft), (K::Cable, S::BottomLeft)],
        write,
    ),
    slot("wire.potential", "potential", Params::Choose(Choices::Potentials), "Set potential", Icon::Wire, &[(K::Wire, S::TopLeft)], write),
    // The wheel has one of the two: what the number is not now.
    slot(
        "wire.inline",
        "wirelabelform",
        Params::App(App::NumberForm(Some(FormWord::Inline))),
        "Inline",
        Icon::TextSlot,
        &[(K::Wire, S::Left)],
        write,
    ),
    slot("wire.above", "wirelabelform", Params::App(App::NumberForm(Some(FormWord::Above))), "Above", Icon::Text, &[], write),
    slot("wire.formassetting", "wirelabelform", Params::App(App::NumberForm(Some(FormWord::Setting))), "As the setting", Icon::Text, &[], write),
    slot("wireend.connect", "connect", Params::StartAt, "Connect", Icon::Connect, &[(K::WireEnd, S::Top)], write),
    slot("wireend.disconnect", "disconnect", Params::Id(IdOf::End), "Disconnect", Icon::Disconnect, &[(K::WireEnd, S::TopRight)], write),
    // ---- Terminal.
    slot(
        "terminal_block.label",
        "terminalblocklabel",
        Params::App(App::EditBox(BoxOf::TerminalLabel)),
        "Edit label",
        Icon::Edit,
        &[(K::TerminalBlock, S::Top)],
        write,
    ),
    slot("terminal_block.jumper", "jumperbar", Params::StartAt, "Jumper bar", Icon::Connect, &[(K::TerminalBlock, S::TopRight)], write),
    slot(
        "terminal_block.plan",
        "stripplan",
        Params::App(App::TerminalStripPlan),
        "Go to strip plan",
        Icon::GoTo,
        &[(K::TerminalBlock, S::Right)],
        ok,
    ),
    slot("terminal_block.row", "", Params::App(App::TerminalStripRow), "Show row", Icon::ShowRow, &[(K::TerminalBlock, S::BottomRight)], ok),
    // The wheel has one of the two: what the terminal does not do now.
    slot(
        "terminal_block.newnumber",
        "setprop",
        Params::App(App::NewNumberAfter(true)),
        "New number after",
        Icon::Number,
        &[(K::TerminalBlock, S::TopLeft)],
        write,
    ),
    slot("terminal_block.onenumber", "setprop", Params::App(App::NewNumberAfter(false)), "One number through", Icon::Number, &[], write),
    slot("terminal_block.accessory", "accessory", Params::StartAt, "Accessory", Icon::TerminalBlock, &[], write),
    // On a jumper bar's line only ([`wheel_for`]).
    Action {
        id: "jumper.hide",
        command: "jumperbar",
        params: Params::Id(IdOf::HideJumperBar),
        label: "Hide jumper bar",
        icon: Icon::Eye,
        group: None,
        wheel: &[],
        key: None,
        search: &[],
        searchable: false,
        enabled: write,
    },
    // ---- Cable.
    slot("cable.view", "cableview", Params::Choose(Choices::CableViews), "Cable view", Icon::Eye, &[(K::Cable, S::TopRight)], ok),
    slot("cable.goto", "cablegoto", Params::App(App::CableReference), "Go to reference", Icon::GoTo, &[(K::Cable, S::Right)], has_reference),
    slot("cable.row", "", Params::App(App::CableRow), "Show row", Icon::ShowRow, &[(K::Cable, S::BottomRight)], ok),
    slot("cable.join", "cablefan", Params::StartAt, "Join", Icon::Junction, &[], write),
    slot("cable.edittag", "cableedit", Params::App(App::EditBox(BoxOf::CableTag)), "Edit tag", Icon::Edit, &[(K::Cable, S::Top)], write),
    slot("cable.cores", "cablecore", Params::StartAt, "Core labels", Icon::Number, &[], write),
    slot(
        "reference.addhere",
        "addreference",
        Params::StartAt,
        "Add reference",
        Icon::GoTo,
        &[(K::Cable, S::TopLeft), (K::WireEnd, S::TopLeft)],
        write,
    ),
    // ---- Text.
    slot("text.edit", "", Params::App(App::EditText), "Edit", Icon::Edit, &[(K::Text, S::Top)], write),
    slot("text.hide", "showtext", Params::StartAt, "Hide", Icon::Eye, &[(K::Text, S::BottomLeft)], write),
    slot("text.align", "aligntags", Params::StartAt, "Align", Icon::TerminalBlock, &[(K::Text, S::TopLeft)], write),
    // On a hidden text, while hidden texts are shown.
    slot("text.show", "showtext", Params::StartAt, "Show", Icon::Eye, &[], write),
    Action {
        search: &["slide", "nudge", "shift", "tag position"],
        searchable: false,
        ..slot("text.scoot", "textplace", Params::StartWith(&["Straight"]), "Scoot", Icon::ChevronsRight, &[(K::Text, S::Left)], movable)
    },
    Action {
        search: &["back to automatic", "tag position"],
        ..slot("text.reset", "textplace", Params::StartWith(&["Reset"]), "Reset", Icon::Move, &[], movable)
    },
    slot("text.move", "textplace", Params::StartAt, "Move text", Icon::Move, &[], movable),
    slot("text.position", "textplace", Params::Choose(Choices::Anchors), "Position", Icon::Move, &[(K::Text, S::TopRight)], movable),
    // ---- Continuation arrow.
    slot(
        "arrow.head",
        "setprop",
        Params::Choose(Choices::ArrowHeads),
        "Arrow head",
        Icon::GoTo,
        &[(K::Aid, S::TopLeft), (K::Reference, S::TopLeft)],
        on_arrow,
    ),
    slot(
        "device.unlinksymbols",
        "unlinksymbols",
        Params::Id(IdOf::Representation),
        "Unlink symbols",
        Icon::Disconnect,
        &[(K::SymbolLink, S::BottomLeft)],
        write,
    ),
    // ---- Reference.
    slot(
        "reference.editname",
        "setprop",
        Params::App(App::EditBox(BoxOf::ReferenceName)),
        "Edit name",
        Icon::Edit,
        &[(K::Aid, S::Top), (K::Reference, S::Top)],
        on_arrow,
    ),
    slot(
        "reference.row",
        "",
        Params::App(App::ReferenceRow),
        "Show row",
        Icon::ShowRow,
        &[(K::Aid, S::BottomRight), (K::Reference, S::BottomRight)],
        ok,
    ),
    slot(
        "reference.goto",
        "refgoto",
        Params::Id(IdOf::Source),
        "Go to the other end",
        Icon::GoTo,
        &[(K::Reference, S::Right), (K::Aid, S::Right)],
        ok,
    ),
    slot(
        "reference.preview",
        "",
        Params::App(App::PreviewReference),
        "Preview",
        Icon::Eye,
        &[(K::Reference, S::TopRight), (K::Aid, S::TopRight)],
        ok,
    ),
    // ---- Empty page and page row.
    slot(
        "page.properties",
        "pageprops",
        Params::App(App::PageProperties),
        "Page properties",
        Icon::Properties,
        &[(K::EmptyPage, S::Bottom), (K::PageRow, S::Bottom), (K::Enclosure, S::Bottom)],
        ok,
    ),
    slot("page.row", "", Params::App(App::PageRow), "Show page in Pages", Icon::ShowRow, &[(K::EmptyPage, S::BottomRight)], ok),
    slot("page.linerow", "", Params::App(App::LineRow), "Row of this line", Icon::GoTo, &[(K::EmptyPage, S::Right)], ok),
    slot("page.print", "print", Params::App(App::Print), "Print…", Icon::WorkspaceRelease, &[(K::EmptyPage, S::TopLeft)], ok),
    slot(
        "page.new",
        "newpage",
        Params::App(App::NewPage),
        "New page",
        Icon::NewPage,
        &[(K::EmptyPage, S::TopRight), (K::PageRow, S::TopRight)],
        write,
    ),
    slot("page.open", "openpage", Params::App(App::OpenPage), "Open", Icon::GoTo, &[(K::PageRow, S::Right)], ok),
    slot("page.rename", "renamepage", Params::App(App::RenamePage), "Rename", Icon::Edit, &[(K::EmptyPage, S::Top), (K::PageRow, S::Top)], write),
    slot("page.duplicate", "duplicatepage", Params::App(App::DuplicatePage), "Duplicate", Icon::Duplicate, &[(K::PageRow, S::TopLeft)], write),
    slot("page.preview", "", Params::App(App::PreviewPage), "Preview", Icon::Eye, &[], ok),
    slot("page.folder", "newfolder", Params::App(App::NewFolder), "New folder", Icon::Pages, &[], write),
    // ---- The symbol builder.
    Action {
        id: "symbol.edit",
        command: "",
        params: Params::App(App::EditSymbol),
        label: "Edit symbol",
        icon: Icon::Edit,
        group: None,
        wheel: &[(K::Device, S::TopLeft)],
        key: None,
        search: &["symbol builder", "change symbol"],
        searchable: true,
        enabled: ok,
    },
    Action {
        id: "symbol.make",
        command: "",
        params: Params::App(App::MakeSymbol),
        label: "Make symbol",
        // The selection wheel's Right slot goes somewhere: to the builder.
        icon: Icon::GoTo,
        group: None,
        wheel: &[(K::Mixed, S::Right)],
        key: None,
        search: &["symbol from selection", "symbol builder"],
        searchable: true,
        enabled: ok,
    },
    Action {
        id: "symbol.new",
        command: "",
        params: Params::App(App::NewSymbol),
        label: "New symbol",
        icon: Icon::NewSymbol,
        group: None,
        wheel: &[],
        key: None,
        search: &["symbol builder", "draw symbol", "library"],
        searchable: true,
        enabled: ok,
    },
    search_only(
        "symbol.update",
        "symbolupdate",
        Params::App(App::UpdateSymbol),
        "Update symbol",
        Icon::NewSymbol,
        &["update available", "newest version"],
    ),
    search_only(
        "symbol.updatestarters",
        "starterupdate",
        Params::App(App::UpdateStarters),
        "Update built-in symbols from library",
        Icon::NewSymbol,
        &["update from library", "out of date", "built-in symbols"],
    ),
    // ---- Found with Ctrl+Space only (no slot yet, or not about one object).
    Action {
        id: "find.symbol",
        command: "symbols",
        params: Params::App(App::FindSymbol),
        label: "Find symbol",
        icon: Icon::Search,
        group: None,
        wheel: &[],
        key: None,
        search: &["library", "symbol search"],
        searchable: true,
        enabled: ok,
    },
    search_only(
        "component.convert",
        "convertcomponent",
        Params::Selected,
        "Symbol from drawing",
        Icon::Devices,
        &["drawn lines into a symbol", "make component", "device"],
    ),
    search_only("component.addpoint", "addconnectionpoint", Params::Start, "Add connection point", Icon::Connect, &["terminal", "pin"]),
    search_only("device.mirrortable", "mirrormove", Params::Start, "Move contact table", Icon::Move, &["mirror table", "cross reference"]),
    search_only(
        "device.mainsymbol",
        "mainsymbol",
        Params::Id(IdOf::Representation),
        "Make main symbol",
        Icon::Devices,
        &["main symbol", "additional main symbol"],
    ),
    search_only(
        "structure.moveup",
        "designationmove",
        Params::App(App::Structure(crate::commands::ribbon::StructureRun::MoveUp)),
        "Move up a level",
        Icon::Move,
        &["promote", "outdent", "location", "function", "structure"],
    ),
    search_only(
        "structure.moveunder",
        "designationmove",
        Params::App(App::Structure(crate::commands::ribbon::StructureRun::MoveUnder)),
        "Move under the one above",
        Icon::Move,
        &["demote", "indent", "location", "function", "structure"],
    ),
    search_only("wire.busbar", "busbar", Params::App(App::MakeBusbar), "Make busbar", Icon::Connect, &["busbar", "comb busbar", "bar"]),
    search_only("device.deleteany", "ecaddelete", Params::App(App::Template), "Delete electrical object", Icon::Delete, &["remove"]),
    search_only("object.setprop", "setprop", Params::App(App::Template), "Set property", Icon::Properties, &["tag", "description"]),
    search_only("wire.jointool", "joinwires", Params::Start, "Join wires", Icon::Junction, &["repair"]),
    search_only("wire.connecttool", "connect", Params::Start, "Connect", Icon::Connect, &["attach"]),
    search_only("wire.disconnecttool", "disconnect", Params::Start, "Disconnect", Icon::Disconnect, &["detach"]),
    search_only("point.notused", "pointnotused", Params::Start, "Not used", Icon::Close, &["connection point", "spare", "unused", "no connection"]),
    search_only(
        "wire.fix",
        "fixwirenumbers",
        Params::App(App::FixWires(true)),
        "Fix number",
        Icon::Number,
        &["wire tag", "wire number", "keep", "lock"],
    ),
    search_only(
        "wire.turnnumber",
        "wirelabelform",
        Params::App(App::NumberForm(None)),
        "Above / Inline",
        Icon::TextSlot,
        &["wire tag", "wire number", "label form", "in line", "swap"],
    ),
    search_only(
        "wire.free",
        "fixwirenumbers",
        Params::App(App::FixWires(false)),
        "Free number",
        Icon::Number,
        &["wire tag", "wire number", "release"],
    ),
    search_only("connector.renamepin", "pinlabel", Params::App(App::RenamePin), "Rename pin", Icon::Edit, &["pinlabel", "connector pin", "pin name"]),
    search_only(
        "terminal_block.accessorytool",
        "accessory",
        Params::Start,
        "Strip accessory",
        Icon::TerminalBlock,
        &["endplate", "partition", "marker"],
    ),
    search_only("terminal_block.toposition", "toposition", Params::Id(IdOf::Device), "Make strip position", Icon::TerminalBlock, &["fuse terminal"]),
    search_only("cable.viewtool", "cableview", Params::Start, "Cable view", Icon::Eye, &["fan", "traditional"]),
    // A mechanical link between symbols of one device: pick the one keeping the tag, then the others.
    search_only("device.linksymbols", "linksymbols", Params::StartWith(&[]), "Link symbols", Icon::Connect, &["mechanical link", "dashed line"]),
    search_only("cable.astext", "cableview", Params::CableView(ViewParam::Text), "Draw cable as text", Icon::Cable, &["no slash", "core text"]),
    search_only("cable.asslash", "cableview", Params::CableView(ViewParam::Traditional), "Draw cable with a slash", Icon::Cable, &["traditional"]),
    search_only("cable.corestool", "cablecore", Params::Start, "Core label", Icon::Number, &["core", "colour"]),
    search_only("cable.jointool", "cablefan", Params::Start, "Cable join", Icon::Junction, &["fan", "trunk"]),
    search_only("reference.gototool", "cablegoto", Params::Start, "Go to reference", Icon::GoTo, &["other end", "cross-reference"]),
    search_only("cable.add", "cableadd", Params::App(App::EditBox(BoxOf::IntoCable)), "Add to cable", Icon::Cable, &["group wires"]),
    search_only("wire.takeoffcable", "cabletakeoff", Params::Id(IdOf::Conductors), "Take off cable", Icon::Disconnect, &["remove from cable"]),
    search_only("text.showhidetool", "showtext", Params::Start, "Show or hide text", Icon::Eye, &["hide tag"]),
    search_only(
        "wire.numberagain",
        "textplace",
        Params::StartWith(&["Another"]),
        "Copy number",
        Icon::Number,
        &["wire number at another place", "show number again", "second number"],
    ),
    // The same from a wire's wheel: the copy goes where the wheel opened.
    Action { searchable: false, ..search_only("wire.copynumberhere", "textplace", Params::Id(IdOf::CopyNumber), "Copy number", Icon::Number, &[]) },
    search_only(
        "text.aligntool",
        "aligntags",
        Params::Selected,
        "Align tags",
        Icon::TerminalBlock,
        &["line up", "level", "wire tag", "wire number", "device tag", "same height", "row"],
    ),
    search_only("text.movetool", "textplace", Params::Start, "Move text", Icon::Move, &["tag position"]),
    search_only("wire.order", "showwireorder", Params::Start, "Show wire order", Icon::Number, &["order", "sequence", "run"]),
    search_only("text.hidden", "hiddentext", Params::Start, "Show hidden text", Icon::Eye, &["dimmed"]),
    search_only(
        "device.propertiestool",
        "deviceprops",
        Params::Start,
        "Device properties",
        Icon::Properties,
        &["manufacturer", "part number", "maker"],
    ),
    search_only("device.deletetool", "devicedelete", Params::Start, "Delete device", Icon::Delete, &["remove"]),
    search_only("numbering.renumber", "renumber", Params::App(App::Renumber), "Renumber devices", Icon::Number, &["tags"]),
    search_only(
        "numbering.wires",
        "renumberwires",
        Params::App(App::RenumberWires),
        "Renumber all wires",
        Icon::Number,
        &["wire tags", "wire numbers", "again", "clear", "fixed"],
    ),
    search_only(
        "numbering.wires.unnumbered",
        "renumberwires",
        Params::App(App::NumberWires(WireRun::Unnumbered)),
        "Number wires",
        Icon::Number,
        &["wire tags", "assign", "update", "insert wire numbers", "unnumbered"],
    ),
    search_only(
        "numbering.wires.page",
        "renumberwires",
        Params::App(App::NumberWires(WireRun::Page)),
        "Number wires on this page",
        Icon::Number,
        &["wire tags", "assign", "wire numbers"],
    ),
    search_only(
        "numbering.wires.takeoff",
        "renumberwires",
        Params::App(App::TakeNumbersOff),
        "Take numbers off",
        Icon::Number,
        &["wire tags", "wire numbers", "clear", "remove", "delete"],
    ),
    search_only("numbering.finalise", "finalise", Params::App(App::Finalise), "Finalise numbering", Icon::Number, &["provisional"]),
    // The card commands, found with Ctrl+Space until a card wheel.
    group_app(
        "plc.slot_number",
        "plcslot",
        App::Template,
        "Slot…",
        Icon::Devices,
        Some((ToolGroup::Plc, 3)),
        &["plc", "rack", "card", "plc slot", "move slot"],
        write,
    ),
    group_app(
        "plc.channels",
        "plcchannels",
        App::Template,
        "Channel…",
        Icon::Connect,
        Some((ToolGroup::Plc, 4)),
        &["plc", "channel", "place channels", "fence", "spare", "remaining"],
        write,
    ),
    // ---- A panel layout page's groups: footprints from the list, rails and trunking by type, cut-outs and
    // dimensions; and the wheels of a footprint and a panel item.
    tool("panel.place", "placefootprint", "Place from list", Icon::Pin, ToolGroup::PanelDevice, 0, &["footprint", "place", "panel", "not in panel"]),
    with(
        "panel.place_tag",
        "placefootprint",
        &["Tag"],
        "Place by tag\u{2026}",
        Icon::Search,
        ToolGroup::PanelDevice,
        1,
        &["footprint", "place", "tag"],
    ),
    with("panel.rail.ts35x7_5", "rail", &["PRofile", "ts35x7.5"], "TS35 \u{d7} 7.5", Icon::Line, ToolGroup::Rail, 0, &["rail", "din"]),
    with("panel.rail.ts35x15", "rail", &["PRofile", "ts35x15"], "TS35 \u{d7} 15", Icon::Line, ToolGroup::Rail, 1, &["rail", "din"]),
    with("panel.rail.ts15", "rail", &["PRofile", "ts15"], "TS15", Icon::Line, ToolGroup::Rail, 2, &["rail", "din"]),
    with("panel.trunking.slotted", "trunking", &["Type", "slotted"], "Slotted", Icon::Rectangle, ToolGroup::Trunking, 0, &["trunking", "duct"]),
    with("panel.trunking.closed", "trunking", &["Type", "closed"], "Closed", Icon::Rectangle, ToolGroup::Trunking, 1, &["trunking", "duct"]),
    with("panel.trunking.tray", "trunking", &["Type", "tray"], "Tray", Icon::Rectangle, ToolGroup::Trunking, 2, &["trunking", "duct", "tray"]),
    with("panel.cutout.rect", "cutout", &["Rectangle"], "Rectangle", Icon::Rectangle, ToolGroup::CutOut, 0, &["cut-out", "hole", "fan"]),
    with("panel.cutout.round", "cutout", &["ROund"], "Round", Icon::Circle, ToolGroup::CutOut, 1, &["cut-out", "hole", "push button"]),
    Action {
        search: &["fitted plate", "gland plate", "connector plate", "mounting plate"],
        ..slot("panel.fitted_plate", "fittedplate", Params::Start, "Fitted plate", Icon::Rectangle, &[], write)
    },
    Action {
        search: &["busbar", "comb busbar", "lay busbar"],
        ..slot("panel.busbar", "panelbusbar", Params::Start, "Comb busbar", Icon::Connect, &[], write)
    },
    Action { search: &["note", "panel note", "rail note"], ..slot("panel.note", "panelnote", Params::Start, "Note", Icon::Edit, &[], write) },
    with("panel.dimension.h", "dimension", &["Horizontal"], "Horizontal", Icon::Polyline, ToolGroup::Dimension, 0, &["dimension", "measure"]),
    with("panel.dimension.v", "dimension", &["Vertical"], "Vertical", Icon::Polyline, ToolGroup::Dimension, 1, &["dimension", "measure"]),
    Action {
        searchable: false,
        ..slot("footprint.edittag", "setprop", Params::App(App::EditBox(BoxOf::DeviceTag)), "Edit tag", Icon::Edit, &[(K::Footprint, S::Top)], write)
    },
    panel_label("footprint.showtag", "Show tag", LabelShows::Tag, LookOrNone::Inline),
    panel_label("footprint.hidetag", "Hide tag", LabelShows::Tag, LookOrNone::None),
    panel_label("footprint.showbomref", "Show BOM ref", LabelShows::BomRef, LookOrNone::Balloon),
    panel_label("footprint.hidebomref", "Hide BOM ref", LabelShows::BomRef, LookOrNone::None),
    Action {
        search: &["butt", "gaps", "rail"],
        ..slot("footprint.closeup", "closeup", Params::App(App::CloseUp), "Close up", Icon::Collapse, &[(K::Footprint, S::TopLeft)], write)
    },
    // The wheel has the one that fits the item.
    Action {
        searchable: false,
        ..slot("panelitem.editlength", "", Params::App(App::EditBox(BoxOf::PanelLength)), "Edit length", Icon::Edit, &[(K::PanelItem, S::Top)], write)
    },
    Action { searchable: false, ..slot("panelitem.editsize", "", Params::App(App::EditBox(BoxOf::PanelSize)), "Edit size", Icon::Edit, &[], write) },
    Action {
        searchable: false,
        ..slot("panelitem.row", "", Params::App(App::PartRow), "Show row", Icon::ShowRow, &[(K::PanelItem, S::BottomRight)], ok)
    },
    Action {
        searchable: false,
        ..slot("panelitem.drilling", "", Params::App(App::DrillingDrawing), "Drilling drawing", Icon::GoTo, &[(K::PanelItem, S::Right)], ok)
    },
    slot("panel.move", "panelmove", Params::StartAt, "Move", Icon::Move, &[(K::Footprint, S::Left), (K::PanelItem, S::Left)], write),
    slot("panel.rotate", "panelrotate", Params::StartAt, "Rotate", Icon::Rotate, &[(K::Footprint, S::TopRight), (K::PanelItem, S::TopRight)], write),
    slot("panel.copy", "panelcopy", Params::StartAt, "Copy", Icon::Duplicate, &[(K::PanelItem, S::TopLeft)], write),
    slot("panel.array", "panelarray", Params::StartAt, "Array on panel", Icon::DeviceGrid, &[], write),
    slot("footprint.goto", "contacts", Params::App(App::GotoOther), "Go to drawing", Icon::GoTo, &[(K::Footprint, S::Right)], has_other),
    slot("footprint.remove", "removefootprint", Params::StartAt, "Remove from panel", Icon::Delete, &[(K::Footprint, S::BottomLeft)], write),
    slot("panelitem.delete", "deletepanelitem", Params::StartAt, "Delete", Icon::Delete, &[(K::PanelItem, S::BottomLeft)], write),
    Action {
        id: "enclosure.delete",
        command: "deleteenclosure",
        params: Params::App(App::DeleteEnclosure),
        label: "Delete enclosure",
        icon: Icon::Delete,
        group: None,
        wheel: &[(K::Enclosure, S::BottomLeft)],
        key: None,
        search: &["remove panel", "delete cabinet", "layout page"],
        searchable: true,
        enabled: write,
    },
    search_only("plc.channel", "plcchannel", Params::App(App::Template), "Channel data", Icon::Edit, &["plc", "channel", "description", "pin"]),
    search_only("plc.address", "plcaddress", Params::App(App::Template), "PLC addresses", Icon::Number, &["plc", "address", "fix addresses", "pin"]),
    // The link to a 3D program: the panel layout page's 3D layout section and the drawing's Drawing from 3D
    // section do the same with fields.
    Action {
        id: "panel.export3d",
        command: "panelexport",
        params: Params::App(App::Template),
        label: "Export for 3D",
        icon: Icon::Share,
        group: None,
        wheel: &[],
        key: None,
        search: &["export 3d", "3d", "panel exchange"],
        searchable: true,
        enabled: ok,
    },
    search_only(
        "panel.update3d",
        "panelfrom3d",
        Params::App(App::Panels(PanelsRun::UpdateFrom3d)),
        "Update from 3D",
        Icon::History,
        &["update from 3d", "3d", "solidcraft"],
    ),
    search_only("panel.detach3d", "paneldetach", Params::App(App::Panels(PanelsRun::Detach)), "Detach from 3D", Icon::Disconnect, &["detach", "3d"]),
    search_only("panel.follow3d", "panelfollow", Params::App(App::Panels(PanelsRun::Follow)), "Follow 3D again", Icon::Connect, &["follow", "3d"]),
];

const fn search_only(
    id: &'static str, command: &'static str, params: Params, label: &'static str, icon: Icon, search: &'static [&'static str],
) -> Action {
    let enabled = match params {
        Params::App(App::FindSymbol | App::FindText) => ok,
        _ => write,
    };
    Action { id, command, params, label, icon, group: None, wheel: &[], key: None, search, searchable: true, enabled }
}

/// ECAD commands no action shows, each with the reason (nothing is defined twice,
/// and nothing a person needs is reachable only by typing).
pub const PROGRAMMATIC_ONLY: &[(&str, &str)] = &[
    ("fieldrules", "a read; Settings \u{25b8} Checks lists the fields"),
    ("fieldrule", "Settings \u{25b8} Checks: a field's Required switch, Shown as and Reset"),
    ("applyfielddefaults", "Settings \u{25b8} Checks: Apply company defaults"),
    ("requirenofields", "Settings \u{25b8} Checks: Require none"),
    ("checkrules", "a read; Settings \u{25b8} Checks lists the checks"),
    ("checkrule", "Settings \u{25b8} Checks: a check's switch and Reset"),
    ("ignorecheck", "the Checks screen: Ignore and Put back on a row, and Ctrl+I"),
    // Project ▸ Power shows the same rows; the Settings potentials table renames.
    ("power", "a read; Project \u{25b8} Power \u{25b8} Current shows the same rows"),
    ("heat", "a read; Project \u{25b8} Power \u{25b8} Heat shows the same cards and rows"),
    ("powergroup", "Settings \u{25b8} Panel, power and ratings: Diversity groups; a load's Properties, Diversity group"),
    ("renamepotential", "Wiring \u{25b8} Potentials: editing a name runs it"),
    ("showonpage", "Draw \u{25b8} Check \u{25b8} Show: Potential, Open ends and Representations run it"),
    ("plcterminals", "a slot's Properties set its terminals"),
    ("networkconnection", "Properties' Network connections section adds, changes and removes them"),
    ("networkcable", "a port's Cable to list in Properties' Network connections section joins two ports"),
    ("pointrole", "the Symbol panel's Connection points rows set it"),
    ("poles", "the Checks screen: the buttons on a protective device with no poles marked"),
    ("pointwires", "the Symbol panel's Connection points rows set it"),
    ("subpart", "the device inspector's Part of and Name there fields set the same relation"),
    ("partset", "the device inspector's part fields run it with the manufacturer and part number together"),
    ("strip", "the Device panel's Terminals offered, Markers per card and Jumper bar length rows run it on a strip"),
    (
        "strippart",
        "the Device panel's strip part rows and a terminal's Properties run it on a strip, Settings \u{25b8} Terminals and connectors on the project",
    ),
    ("pointheading", "the Symbol panel's Connection points, Headings"),
    ("contactdescription", "the Symbol panel's Description field sets it"),
    ("linkdevices", "the Device panel's Linked devices, Link to"),
    ("unlinkdevices", "the Device panel's Linked devices, the cross on a row"),
    ("enclosure", "+ Page \u{25b8} Panel layout makes one; its Properties change it, its Heat section what is typed of its heat"),
    ("panelautoplace", "Layout \u{25b8} Auto place"),
    ("modifyunderlay", "the Page card's Background section sets the scale"),
    ("deleteunderlay", "the Page card's Background section, Delete"),
    ("underlayinfo", "a read; the Page card's Background section shows it"),
    ("panelfrom3dinfo", "a read, for commands and agents"),
    // What an agent reads first and how it wires two points without drawing; a person draws with Wire.
    ("project", "None: agents and commands read the project at a glance"),
    ("connectpoints", "None: agents and commands wire two connection points; a person draws with Wire"),
    // The inspector's Location and Function rows, and
    // Settings ▸ Project info's Functions and locations card.
    ("setlocation", "Inspector ▸ Device: Location rows"),
    ("conflicts", "The prompt strip's conflict list: Move and Leave"),
    ("setfunction", "Inspector ▸ Device: Function row"),
    ("designations", "Settings ▸ Project info: Functions and locations"),
    ("designationadd", "Devices ▸ Structure: Add, and an entry's menu"),
    ("designationedit", "Devices ▸ Structure: a tag or description cell"),
    ("designationmerge", "Devices ▸ Structure: Merge into"),
    ("designationremove", "Devices ▸ Structure: Remove"),
    ("setdefault", "Settings ▸ Standards"),
    // The standard header and the style detail on Settings ▸ Standards.
    ("standard", "Settings ▸ Standards: the standard header"),
    ("setstyle", "Settings ▸ Standards: a style's detail"),
    ("connectortype", "Save as type in the connector builder and in a connector's Properties"),
    ("customtype", "Custom on a cable's type and glands and on a wire's type: the boxes under it"),
    ("deletestyle", "Settings ▸ Standards: a style's Delete…"),
    ("promote", "Settings ▸ Standards: Promote to standard"),
    ("styles", "a read; Settings ▸ Standards shows the catalogues"),
    // The Book's folder row and header menu, and the Page tab's front pages.
    ("folderprops", "the Book: a folder row's Start number…"),
    ("renumberpages", "the Book: Renumber pages"),
    ("deletepage", "the Page tab's front page toggles, and the Book's Delete on generated pages"),
    // Library ▸ Images lists, adds, renames, replaces and removes them.
    ("images", "a read; Library ▸ Images lists them"),
    ("addimage", "Library ▸ Images: Add image"),
    ("renameimage", "Library ▸ Images: the name cell"),
    ("replaceimage", "Library ▸ Images: Replace"),
    ("removeimage", "Library ▸ Images: Remove"),
    ("cleanupimages", "Library ▸ Images: Clean up"),
    ("modifytext", "The Device card on a picked text; by hand a double click, its grips and Move"),
    ("modifyshapes", "The Device card on picked shapes and the Page card on picked trunking runs and cut-outs: Fill, Bring to front, Send to back"),
    ("findtext", "a read; Find and replace lists the texts"),
    ("modifyplacedimage", "The Device card on a picked image; by hand its grips, Move and Rotate"),
    ("deleteplacedimage", "Delete on a picked image"),
    ("deviceimages", "The Device card: Images"),
    ("projectlogo", "Settings ▸ Project info: Logo"),
    // Library ▸ Title blocks reads and writes them (the list, the editor's Save, Import DXF).
    ("titleblocks", "a read; Library ▸ Title blocks lists them"),
    ("titleblock", "Library ▸ Title blocks: + Title block and the editor's Save"),
    ("titleblockimport", "Library ▸ Title blocks: Import DXF and the Logo tool"),
    ("wiretype", "the wire inspector's Wire type row"),
    ("canvassheet", "the person's paper or dark sheet choice, display only"),
    ("agentaccess", "Settings ▸ Agent access"),
    ("agentsession", "the Agent panel"),
    ("cablereferences", "a read for agents and tests; the cable wheel's go-to uses the references"),
    ("drawtable", "typed in the command window (no tool button yet); draws plain lines and texts"),
    ("devices", "a read; the Devices tab and Lists show it"),
    ("tagsettings", "Settings ▸ Tags and numbering"),
    ("nets", "a read for agents"),
    ("checks", "a read; the Checks drawer shows it"),
    ("movepage", "the Pages tab (drag)"),
    ("ecadinspect", "developer tools"),
    ("history", "the History tab"),
    ("steps", "the History tab"),
    ("pointinfo", "the History tab"),
    ("checkpoint", "the History tab"),
    ("showpoint", "the History tab"),
    ("closepoint", "the History tab"),
    ("restore", "the History tab"),
    ("branches", "the History tab"),
    ("branch", "the History tab"),
    ("renamebranch", "the History tab"),
    ("switchbranch", "the History tab"),
    ("archivebranch", "the History tab"),
    ("reopenbranch", "the History tab"),
    ("merge", "the History tab's merge view"),
    ("undomerge", "the History tab"),
    ("numbering", "Settings ▸ Tags and numbering"),
    ("wiresettings", "Settings ▸ Wires and cables, and Wiring ▸ Potentials"),
    ("bom", "Release and Lists ▸ Reports"),
    ("wirelist", "Release and Lists ▸ Reports"),
    ("wiretypes", "Release and Lists ▸ Reports"),
    ("cablelist", "Release and Lists ▸ Reports"),
    ("labels", "Report ▸ Labels"),
    ("printbook", "Release ▸ Publish ▸ Print Book"),
    ("exportdxf", "Release ▸ Publish ▸ DXF"),
    ("reports", "Lists ▸ Reports"),
    ("prerelease", "Release ▸ Revisions ▸ Release"),
    ("release", "Release ▸ Revisions ▸ Release"),
    ("projectprops", "Settings ▸ Project info"),
    ("renamefolder", "the Pages tab"),
    ("movefolder", "the Pages tab"),
    ("deletefolder", "the Pages tab"),
    ("revision", "Settings ▸ Versions and backups ▸ Revisions…"),
    ("issuerevision", "Settings ▸ Versions and backups ▸ Revisions…"),
    ("openrevision", "Settings ▸ Versions and backups ▸ Revisions…"),
    ("closerevision", "Settings ▸ Versions and backups ▸ Revisions…"),
    ("comparerevisions", "Release ▸ Revisions ▸ Compare"),
    ("closecompare", "Release ▸ Revisions ▸ Compare"),
    ("cloudchanges", "Release ▸ Revisions ▸ Cloud what changed"),
    ("undoissue", "Settings ▸ Versions and backups ▸ Revisions…"),
    ("cablecores", "Lists ▸ Reports"),
    ("textstyle", "Settings ▸ Standards"),
    ("pagetexts", "a read for agents"),
    ("defaults", "Settings ▸ Standards"),
    ("references", "a read for agents"),
    ("plcnodes", "a read; Lists ▸ PLC draws its tiles"),
    ("iolist", "a read; Lists ▸ PLC shows it"),
    // Project ▸ PLC's card header, Compare and Import tags.
    ("plcmakevariables", "Project ▸ PLC ▸ Make PLC variables"),
    ("plcexport", "Project ▸ PLC ▸ Export PLC variables"),
    ("importlist", "File ▸ Import a list…, Import on Devices ▸ Devices, Wiring ▸ Wires and Wiring ▸ Cables, and Project ▸ PLC ▸ Import I/O list"),
    ("plcimport", "Project ▸ PLC ▸ Import PLC variables"),
    ("plctype", "Project ▸ PLC ▸ the slot's PLC type in Properties"),
    ("strippaste", "Terminals ▸ Strips: Ctrl+V in the table, and the ribbon's Paste"),
    ("placebyrule", "Terminals ▸ Strips: the ribbon's Place by rule, and the Checks row's Place them"),
    ("todevice", "Terminals ▸ Strips: the ribbon's Promote on a fuse terminal, and its menu's Make it a device"),
    ("stripnew", "Terminals ▸ Strips: the ribbon's New strip"),
    ("plcadd", "Project ▸ PLC ▸ Add node, Add slot and a free slot's Add a slot"),
    ("partline", "Parts in Draw's Device card, and Project ▸ Devices' right panel"),
    ("bomitem", "Lists ▸ Reports ▸ BOM ▸ + Item"),
    ("bomorder", "Devices ▸ Parts list: the Order qty cell's list"),
    ("outputset", "Release ▸ Publish: the Sets group, and the ticks and settings while a set is shown"),
    ("outputsetremove", "Release ▸ Publish ▸ Delete"),
    ("report", "Wiring ▸ Wires ▸ Update page, and the Properties of a report page"),
    ("reportremove", "typed, and for agents"),
    ("bomsetup", "Devices ▸ Parts list ▸ BOM setup…"),
    ("partfield", "Devices ▸ Parts list: a part's field typed on the purchase list, and Checks' Use … for all"),
    // The builder's Save and the review drawer.
    ("symbolnew", "the builder's Save"),
    ("symboledit", "the builder's Save"),
    ("symbolimpact", "the builder's review drawer"),
    ("makesymbol", "the builder's Save (Make symbol)"),
    // No wheel slot.
    ("contcaption", "the command line and the inspector's Caption row"),
    // The Rating section of Project ▸ Wires and Cables, and
    // Settings ▸ Standards ▸ Rating tables; no wheel slot.
    ("rating", "the Rating section of Project ▸ Wires and Cables"),
    ("ratingtable", "Settings ▸ Standards ▸ Rating tables"),
    ("ratings", "a read; the Rating sections show the same results"),
    // The cable manager on Wiring ▸ Cables.
    ("cablenew", "Wiring ▸ Cables: the ribbon's Add cable"),
    ("ecadduplicate", "Devices and Wiring ▸ Cables: the ribbon's Duplicate"),
    ("cableremove", "Wiring ▸ Cables: the ribbon's Remove (refused for a drawn cable)"),
];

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
