//! Reach: what an agent runs to do what a window action does. The window offers actions in two
//! tables, the action table ([`crate::commands::actions::ACTIONS`]) and the ribbon
//! ([`crate::commands::ribbon`]); each says here which command does the same, so an agent (MCP,
//! headless or bridged) can do everything a person can.
//!
//! # Semantics
//! - [`Reach::Command`] names the command an agent runs for the same result: the one the action runs, or
//!   the one whose reply holds what the action shows. A test checks every named command is one an agent
//!   is offered (`ecad_engine::agent::policy::offered`).
//! - [`Reach::Window`] is an action only the window needs, on purpose: a view (a tab, a panel, a column,
//!   a filter, the zoom), a go-to, a selection, the state of an editor or a form, or the operating
//!   system's file manager. Its reason says why, and where an agent reads the same thing.
//! - [`Reach::Gap`] is an action an agent should be able to do and cannot yet: listed in [`GAPS`] with what
//!   is missing, until a command reaches it (the list then fails as stale).
//! - The window's own reasons are its own: nothing here is translated or shown.
//! - [`App`] and [`ShellRun`] are matched whole, so a new window action does not build until its reach is
//!   written here; a new action-table row whose command agents are not offered, or naming none, fails a test
//!   until it names one, or [`WINDOW_ONLY`] or [`GAPS`] lists it.
//!
//! # Inside cards, panels, Settings pages and dialogs
//! A button or an edit inside a card or a panel changes the project only by running a registered command (its
//! JSON form, a typed request or a command line). A test reads `ecad-app`'s sources and checks:
//! - every command the window names there is offered to agents, or [`WINDOW_COMMANDS`] says why not;
//! - every parameter the window gives such a command is one an agent may give too, or [`WINDOW_PARAMS`] says
//!   why not (a path on disk: an agent passes the data instead);
//! - every source file that changes the open project's state outside a command (`ProjectHandle::configure`)
//!   is in [`CONFIGURE`], with what it changes there: the view, the window's own questions or kept copies,
//!   never the design.
//!
//! A row that is no longer true fails as stale.
//!
//! This module is data and pure functions: no UI toolkit, no project reads.

use crate::commands::actions::{Action, App, BoxOf, Params};
use crate::commands::ribbon::{
    CableRun, CalcRun, ImagesRun, LibraryRun, PanelsRun, PartsRun, PlcRun, PublishRun, ReportPageRun, RevisionRun, RowRun, Run, ShellRun,
    StructureRun, TerminalsRun,
};
use crate::shell::Tab;

/// How an agent does what a window action does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reach {
    /// The command an agent runs for the same result.
    Command(&'static str),
    /// Only the window does it, on purpose: why.
    Window(&'static str),
    /// An agent cannot do it yet: what is missing ([`GAPS`]).
    Gap(&'static str),
}

/// Action-table rows only the window does on purpose, by action id, with why.
pub const WINDOW_ONLY: &[(&str, &str)] = &[
    ("edit.copy", "the operating system's clipboard; an agent copies objects with copy"),
    ("edit.paste", "the operating system's clipboard; an agent copies objects with copy"),
];

/// Action-table rows an agent cannot do yet, by action id, with what is missing.
pub const GAPS: &[(&str, &str)] = &[];

/// Commands the window runs from a card, a panel, a Settings page or a dialog that agents are not offered,
/// by id, with why.
pub const WINDOW_COMMANDS: &[(&str, &str)] = &[
    ("agentaccess", "the person turns agent access on or off; an agent never changes its own access"),
    ("agentsession", "the person starts or ends an agent's session; an agent reads its own with its status"),
    ("dsettings", "the pointer's snap and grid steps, a drafting aid; an agent gives exact points"),
    ("snap", "snaps the pointer, a drafting aid; an agent gives exact points"),
    ("zoom", "the zoom; an agent renders a page with ui.render"),
];

/// Why a path parameter is the window's alone: agents never name files.
const FILE: &str = "a path on disk, which agents never name; an agent passes the same drawing as data, or gets it back as data";

/// Parameters the window gives a command that agents are refused, as (command, parameter, why).
pub const WINDOW_PARAMS: &[(&str, &str, &str)] = &[("panelexport", "path", FILE), ("underlay", "path", FILE)];

/// Why a file's `configure` calls change no design: what they set.
const KEPT: &str = "builds and reads the kept copies a list or a dialog shows; changes nothing stored";

/// Source files under `ecad-app/src` that call `ProjectHandle::configure`, with what they change there. A
/// design change never goes through it: that is a command.
pub const CONFIGURE: &[(&str, &str)] = &[
    ("agent/mod.rs", "the agent bridge's questions and its status as the window shows them"),
    ("canvas/mod.rs", "the page's sheet colours and whether connection points show: the view"),
    ("commands/run.rs", "reads the accessory fixes and the sheet under a point; the go-to ring: the view"),
    ("panels/mod.rs", KEPT),
    ("panels/update_from_3d.rs", "gives the update the drawing read on the background pool, and takes what it says it did"),
    ("power/heat_form.rs", KEPT),
    ("publish/mod.rs", KEPT),
    ("publish/to_printer.rs", "takes the pages to print, drawn as the window shows them, off the project"),
    ("reports/labels.rs", "builds the kept report copies the labels are counted from"),
    ("reports/windows.rs", "builds and reads the kept report copies; takes the open-reports question"),
    ("settings/designations.rs", KEPT),
    ("settings/sheets_window.rs", "clears the window's undo-issue question"),
    ("shell/app.rs", KEPT),
    ("shell/connector.rs", "what the Connector builder is given, each a parameter of its command: what the pins carry and the pieces to buy"),
    ("shell/dialogs.rs", "drops a cancelled merge's kept plan and clears the window's merge question"),
    ("shell/files.rs", "the view settings of a new project and whether the window stays open: the view; this machine's folder for the 3D link"),
    ("shell/intent.rs", "takes the message about a core moved off its cable, to show it at the top of the drawing"),
    ("shell/wire_set.rs", "the choices Multi-wire draws with, each a parameter of its command: which wires, spacing and turn"),
];

/// Why a view needs no command: what it shows comes from read commands an agent runs itself.
const VIEW: &str = "a view of the window: an agent reads the same rows from the list's own command";
/// Why a go-to needs no command: an agent names the page or object in the command it runs.
const GO_TO: &str = "a go-to in the window: the reply of the list's command names the page";
/// Why a greyed item needs no command: the window cannot do it either.
const NOT_BUILT: &str = "not built: greyed in the window too";
/// Why an editor's state needs no command: only what it saves is a change, and that is a command.
const EDITOR: &str = "the editor's own state: what it saves runs its command";

/// The reach of action `a`.
pub fn of_action(a: &Action) -> Reach {
    if let Some((_, why)) = WINDOW_ONLY.iter().find(|(id, _)| *id == a.id) {
        return Reach::Window(why);
    }
    if let Some((_, what)) = GAPS.iter().find(|(id, _)| *id == a.id) {
        return Reach::Gap(what);
    }
    match a.params {
        // A template opens the command field with the command it names.
        Params::App(App::Template) => Reach::Command(a.command),
        Params::App(app) => of_app(app),
        _ => Reach::Command(a.command),
    }
}

/// The reach of what the window does for an [`App`] action.
pub const fn of_app(app: App) -> Reach {
    use Reach::{Command, Window};
    match app {
        App::Select => Window("ends the person's running command; an agent runs JSON forms, which prompt for nothing"),
        App::Properties => Command("deviceprops"),
        App::GotoOther => Command("contacts"),
        App::Lock(_) => Command("locksymbols"),
        App::EditBox(of) => match of {
            BoxOf::CableTag => Command("cableedit"),
            BoxOf::IntoCable => Command("cableadd"),
            BoxOf::TerminalLabel => Command("terminalblocklabel"),
            BoxOf::ReferenceName | BoxOf::DeviceTag => Command("setprop"),
            BoxOf::PanelLength => Command("rail"),
            BoxOf::PanelSize => Command("cutout"),
        },
        App::DeviceRow => Command("devices"),
        App::WireRow => Command("wirelist"),
        App::TerminalStripPlan | App::TerminalStripRow => Command("stripplan"),
        App::CloseUp => Command("closeup"),
        App::PartRow => Command("bom"),
        App::DrillingDrawing => Command("newpage"),
        App::PanelLabel(l) => of_shell(ShellRun::PanelLabel(l)),
        App::NewNumberAfter(_) => Command("setprop"),
        App::ReferenceRow => Command("references"),
        App::SwapTerminal => Command("stripposition"),
        App::CableRow => Command("cablelist"),
        App::ShowNet => Command("net"),
        App::MakeBusbar => Command("busbar"),
        App::CableReference => Command("cablegoto"),
        App::PreviewReference => Command("refgoto"),
        App::EditText => Command("textedit"),
        App::PageProperties => Command("pageprops"),
        App::Print => Command("print"),
        App::PageRow => Window("selects the page's row in the Pages card; `project` lists the pages"),
        App::OpenPage => Command("openpage"),
        App::NewPage => Command("newpage"),
        App::RenamePage => Command("renamepage"),
        App::DuplicatePage => Command("duplicatepage"),
        App::PreviewPage => Window("a preview in the window; an agent renders a page with ui.render"),
        App::NewFolder => Command("newfolder"),
        App::FindSymbol => Command("symbols"),
        App::FindText => Command("replacetext"),
        App::Renumber => Command("renumber"),
        App::RenumberWires | App::NumberWires(_) | App::TakeNumbersOff => Command("renumberwires"),
        App::FixWires(_) => Command("fixwirenumbers"),
        App::NumberForm(_) => Command("wirelabelform"),
        App::Finalise => Command("finalise"),
        App::Background => Command("underlay"),
        // The action names the command its template types: [`of_action`] reads it.
        App::RenamePin => Command("pinlabel"),
        App::Template => Window("types the action's own command in the command field"),
        App::NewSymbol => Command("symbolnew"),
        App::EditSymbol => Command("symboledit"),
        App::MakeSymbol => Command("makesymbol"),
        App::UpdateSymbol => Command("symbolupdate"),
        App::UpdateStarters => Command("starterupdate"),
        App::PlcNodes => Command("plcnodes"),
        App::Structure(r) => of_shell(ShellRun::Structure(r)),
        App::Panels(r) => of_shell(ShellRun::Panels(r)),
        App::DeleteEnclosure => Command("deleteenclosure"),
        App::PlcSlot => Command("place"),
        App::AgentPanel => Window("the person's view of agent sessions; an agent reads its own with agentsession"),
        App::Coming => Window(NOT_BUILT),
    }
}

/// The reach of a ribbon button's run: an action's, a tool group's tools', or the window's own.
pub fn of_run(run: Run) -> Vec<Reach> {
    match run {
        Run::Action(id) => crate::commands::actions::find(id).map_or_else(|| vec![Reach::Command("")], |a| vec![of_action(a)]),
        Run::Group(g) => g.tools().into_iter().map(of_action).collect(),
        Run::Shell(s) => vec![of_shell(s)],
        Run::Menu(m) => m.group(Default::default()).buttons.iter().flat_map(|b| of_run(b.run)).collect(),
        // Greyed in place, as a flyout item not built yet is.
        Run::Off(_) => vec![of_app(App::Coming)],
    }
}

/// The reach of what the window does for a [`ShellRun`] button.
pub const fn of_shell(s: ShellRun) -> Reach {
    use Reach::{Command, Window};
    match s {
        ShellRun::SidePanels | ShellRun::Panel(_) => Window(VIEW),
        ShellRun::Mode(m) => match m.as_bytes() {
            b"grid" | b"points" => Window("shows the grid or the connection points: a view"),
            b"snap" | b"ortho" => Window("a drafting aid for the pointer; an agent gives exact points"),
            b"wireorder" => Command("showwireorder"),
            b"hiddentext" => Command("hiddentext"),
            b"teeform" => Command("setdefault"),
            // Any other mode names no command, and the test says so.
            _ => Command(""),
        },
        ShellRun::Properties => Command("deviceprops"),
        ShellRun::Views => Command("pageprops"),
        ShellRun::Checks | ShellRun::PageChecks => Command("checks"),
        ShellRun::StepCheck(_) => Window("shows the place of the next check; an agent reads them all with checks"),
        ShellRun::Fit => Window("the zoom; an agent renders a page with ui.render"),
        ShellRun::ZoomSelection => Window("the zoom; an agent renders a page with ui.render"),
        ShellRun::Filters => Window("what the person's clicks take; an agent names its objects"),
        ShellRun::ReportPage(r) => match r {
            ReportPageRun::List => Window(GO_TO),
            ReportPageRun::Properties(_) => Command("report"),
            ReportPageRun::Export(_) => {
                Window("copies the page's rows to the clipboard, or saves them as Excel; the list's own command answers them")
            }
        },
        ShellRun::Split => Window(VIEW),
        ShellRun::Show(_) => Command("showonpage"),
        ShellRun::NewPage => Command("newpage"),
        ShellRun::NewFolder => Command("newfolder"),
        ShellRun::RenamePage => Command("renamepage"),
        ShellRun::DuplicatePage => Command("duplicatepage"),
        ShellRun::DeletePage => Command("deletepage"),
        ShellRun::MovePage(_) => Command("movepage"),
        ShellRun::RenumberPages => Command("renumberpages"),
        ShellRun::SheetSettings => Command("projectprops"),
        ShellRun::TitleBlocks => Command("titleblocks"),
        ShellRun::Calculations(tab) => match tab {
            Tab::Heat => Command("heat"),
            Tab::Power => Command("power"),
            _ => Command(""),
        },
        ShellRun::Renumber => Command("renumber"),
        ShellRun::TableExport(_) => Window("copies the shown rows to the clipboard, or saves them as Excel; the list's own command answers them"),
        ShellRun::ImportList(_) => Command("importlist"),
        ShellRun::Labels => Command("labels"),
        ShellRun::TableAddPage => Command("newpage"),
        ShellRun::TableUpdatePage => Command("report"),
        ShellRun::TableColumns | ShellRun::TableGroup => Window(VIEW),
        ShellRun::Plc(p) => match p {
            PlcRun::AddNode => Command("plcadd"),
            PlcRun::Addresses => Command("plcaddress"),
            PlcRun::AddSlot => Command("plcadd"),
            PlcRun::MakePage => Command("plcpage"),
            PlcRun::GoPage => Window(GO_TO),
            PlcRun::ImportIo => Command("plcimport"),
            PlcRun::ExportVariables => Command("plcexport"),
            PlcRun::MakeVariables => Command("plcmakevariables"),
            PlcRun::NotUsed => Command("plcchannel"),
            PlcRun::AddNetwork | PlcRun::NetworkAddress => Command("networkconnection"),
            PlcRun::Connect => Command("networkcable"),
        },
        ShellRun::Calc(c) => match c {
            CalcRun::Peak | CalcRun::Diversity => Command("power"),
            CalcRun::AboveWarn => Window("a filter of the shown rows; power answers every row with its level"),
            CalcRun::GoPage | CalcRun::GoPanel | CalcRun::SourceOnPanel => Window(GO_TO),
        },
        ShellRun::Publish(p) => match p {
            PublishRun::NewSet | PublishRun::DuplicateSet | PublishRun::RenameSet => Command("outputset"),
            PublishRun::DeleteSet => Command("outputsetremove"),
            PublishRun::TickAll | PublishRun::ChangedOnly => Window("ticks the pages to print; printbook and exportdxf take the pages"),
            PublishRun::Release => Command("release"),
            PublishRun::ExportPdf => Command("printbook"),
            PublishRun::ExportDxf => Command("exportdxf"),
            PublishRun::Print => Command("print"),
        },
        ShellRun::Row(r) => match r {
            // A cable is `cablenew`, a strip `stripnew`.
            RowRun::Add | RowRun::Place => Command("place"),
            // A terminal is `stripposition`.
            RowRun::Duplicate => Command("ecadduplicate"),
            // A cable is `cableremove`, a terminal `stripposition`.
            RowRun::Delete => Command("ecaddelete"),
            RowRun::ItsPage | RowRun::OnPanel => Window(GO_TO),
        },
        ShellRun::NumberWires => Command("renumberwires"),
        ShellRun::RenumberWires => Command("renumber"),
        ShellRun::Cable(c) => match c {
            CableRun::Assign => Command("cableslash"),
            CableRun::Swap | CableRun::AddCore => Command("cableedit"),
            CableRun::Spare => Command("setprop"),
        },
        ShellRun::Terminals(t) => match t {
            TerminalsRun::New => Command("stripnew"),
            TerminalsRun::Renumber => Command("renumber"),
            TerminalsRun::Insert | TerminalsRun::MoveUp | TerminalsRun::MoveDown | TerminalsRun::Swap => Command("stripposition"),
            TerminalsRun::Promote | TerminalsRun::Demote => Command("stripposition"),
            TerminalsRun::JumperBar | TerminalsRun::RemoveJumperBar => Command("jumperbar"),
            TerminalsRun::Accessory => Command("accessory"),
            TerminalsRun::Paste => Command("strippaste"),
            TerminalsRun::PlaceByRule => Command("placebyrule"),
            TerminalsRun::ToPosition => Command("toposition"),
        },
        ShellRun::Potential(_) => Command("wiresettings"),
        ShellRun::PanelLabel(l) => Command(match l {
            crate::commands::ribbon::LabelRun::Look(..) => "panellabel",
            crate::commands::ribbon::LabelRun::Auto(_) => "panelautoplace",
        }),
        ShellRun::DeleteEnclosure => Command("deleteenclosure"),
        ShellRun::Panels(p) => match p {
            PanelsRun::Manager | PanelsRun::Drawing | PanelsRun::Layout => Window(VIEW),
            PanelsRun::OnItsPage => Window(GO_TO),
            PanelsRun::Location => Command("designationadd"),
            PanelsRun::Enclosure => Command("enclosure"),
            PanelsRun::Page => Command("newpage"),
            PanelsRun::Export => Command("panelexport"),
            PanelsRun::UpdateFrom3d => Command("panelfrom3d"),
            PanelsRun::Detach => Command("paneldetach"),
            PanelsRun::Follow => Command("panelfollow"),
        },
        ShellRun::Library(l) => match l {
            LibraryRun::Edit => Command("symboledit"),
            LibraryRun::Place => Command("place"),
            LibraryRun::FromDrawing => Command("convertcomponent"),
            LibraryRun::Tool(_) | LibraryRun::Sample | LibraryRun::Snap | LibraryRun::Frame => Window(EDITOR),
            LibraryRun::NewBlock => Command("titleblock"),
            LibraryRun::ImportDxf => Command("titleblockimport"),
            LibraryRun::Images(i) => match i {
                ImagesRun::Add => Command("addimage"),
                ImagesRun::Replace => Command("replaceimage"),
                ImagesRun::Remove => Command("removeimage"),
                ImagesRun::Place => Command("placeimage"),
                ImagesRun::GoTo => Window(GO_TO),
                ImagesRun::CleanUp => Command("cleanupimages"),
            },
        },
        ShellRun::Revision(r) => match r {
            RevisionRun::Issue => Command("issuerevision"),
            RevisionRun::Reopen => Command("openrevision"),
            RevisionRun::OpenFolder => Window("opens the release folder in the operating system's file manager"),
            RevisionRun::Tab => Window(VIEW),
            RevisionRun::Compare => Command("comparerevisions"),
            RevisionRun::Clouds => Command("cloudchanges"),
        },
        ShellRun::Parts(p) => match p {
            PartsRun::Group | PartsRun::Export(_) => Command("bom"),
            PartsRun::Item => Command("bomitem"),
        },
        ShellRun::Structure(r) => match r {
            StructureRun::AddLocation | StructureRun::AddFunction | StructureRun::AddUnder | StructureRun::AddBeside => Command("designationadd"),
            StructureRun::Remove | StructureRun::RemoveUnused => Command("designationremove"),
            StructureRun::Merge => Command("designationmerge"),
            StructureRun::MoveUp | StructureRun::MoveUnder | StructureRun::MoveTo => Command("designationmove"),
            StructureRun::MakeDefault => Command("projectprops"),
            StructureRun::ShowDevices => Command("devices"),
        },
    }
}
