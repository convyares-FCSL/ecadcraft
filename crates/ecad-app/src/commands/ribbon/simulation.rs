//! Simulation's tabs: Live, running the circuit, trying a fault and what is shown on the page; Manage, its tests, what came of them, and the
//! settings, each with groups of its own.

use super::*;
use crate::commands::reach::Reach;

/// What a Simulation ribbon button does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SimulationRun {
    /// Begin to try the circuit, or go on.
    Run,
    /// Let its time stand still.
    Pause,
    /// Pause, and go on for a moment.
    Step,
    /// Everything as drawn, at time 0.
    Reset,
    /// End the trial.
    Stop,
    /// Every breaker and disconnect of the project on, from the incoming one down.
    AllOn,
    AllOff,
    /// Open the list of how fast it goes.
    Speed,
    /// A click cuts a wire, or mends one, until this is pressed again.
    Cut,
    /// Open the list of what feeds the circuit, to take one away.
    SupplyLost,
    MendAll,
    /// Let go of every input of a PLC that is forced.
    ReleaseAll,
    /// Something of the link to a person's own PLC.
    Plc(PlcLinkRun),
    /// The way the current goes.
    Flow,
    /// The colour of each potential.
    Potentials,
    /// Volts and amps on the lines.
    Figures,
    /// What things did over time, at the foot of the page.
    Graph,
    /// A test with nothing in it.
    NewTest,
    CopyTest,
    DeleteTest,
    /// Run the test that is open, without the page.
    RunTest,
    /// Run every test, without the page; or stop them.
    RunAll,
    /// A file with one test or several.
    LoadTests,
    SaveTest,
    /// Every test in one file.
    SaveAll,
    /// Keep the test in the project. Not built: the button is grey and says so.
    AddToProject,
    /// Write the PDF of what Results shows; from anywhere else, go there.
    ExportTests,
    /// What Results shows, as a file.
    SaveResult,
}

/// What a button of the PLC link does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlcLinkRun {
    /// Say where the PLC is, test it and allow writing to it.
    Setup,
    /// Join the trial to the PLC; with none, begin one.
    Connect,
    Disconnect,
    /// Go as fast as the PLC really does, or at the speed that was set again.
    MatchSpeed,
    /// Read the names of the PLC's variables. Nothing is written.
    ReadNames,
    /// Take every variable that is suggested for a channel.
    UseNames,
}

impl PlcLinkRun {
    const fn reach(self) -> Reach {
        use Reach::{Command, Window};
        match self {
            PlcLinkRun::Setup => Window("only a person allows writing to a PLC, and only in this window"),
            PlcLinkRun::Connect | PlcLinkRun::Disconnect | PlcLinkRun::MatchSpeed => {
                Window("joins the person's own trial on the page to their own PLC; an agent has no trial there, and tries the circuit with simulate")
            }
            PlcLinkRun::ReadNames => Window("shows the names of the person's own PLC beside the channels; iolist has the variable of each"),
            PlcLinkRun::UseNames => Command("plcchannel"),
        }
    }
}

impl SimulationRun {
    /// What an agent runs to do the same.
    pub(crate) const fn reach(self) -> Reach {
        use Reach::Window;
        match self {
            SimulationRun::Run
            | SimulationRun::Pause
            | SimulationRun::Step
            | SimulationRun::Reset
            | SimulationRun::Stop
            | SimulationRun::AllOn
            | SimulationRun::AllOff
            | SimulationRun::Speed
            | SimulationRun::Cut
            | SimulationRun::SupplyLost
            | SimulationRun::MendAll
            | SimulationRun::ReleaseAll => {
                Window("the person's own trial on the page; an agent tries the circuit with simulate, which has a test to run")
            }
            SimulationRun::Flow | SimulationRun::Potentials | SimulationRun::Figures | SimulationRun::Graph => {
                Window("what the page shows of the person's own trial; simulate answers states, volts and amps")
            }
            SimulationRun::NewTest
            | SimulationRun::CopyTest
            | SimulationRun::DeleteTest
            | SimulationRun::RunTest
            | SimulationRun::RunAll
            | SimulationRun::LoadTests
            | SimulationRun::SaveTest
            | SimulationRun::SaveAll
            | SimulationRun::ExportTests
            | SimulationRun::SaveResult => Window("the person's own tests, kept by the window; an agent gives its tests to simulate"),
            SimulationRun::AddToProject => Window("not built: the button is grey and says why"),
            SimulationRun::Plc(run) => run.reach(),
        }
    }
}

/// The groups of `tab`.
pub(super) fn groups(tab: Tab) -> &'static [Group] {
    if tab == Tab::Manage { MANAGE } else { LIVE }
}

/// Every tab's groups.
pub(crate) const TABS: &[&[Group]] = &[LIVE, LIVE_JOINED, MANAGE, MANAGE_RESULTS, MANAGE_PLC, MANAGE_PLC_JOINED, MANAGE_SETTINGS];

const fn run(name: &'static str, icon: Icon, run: SimulationRun) -> Button {
    b(name, icon, None, Run::Shell(ShellRun::Simulation(run)))
}

/// By its id: in English it is the word of the flow in a pipe too.
const FLOW: &str = "simulation.ribbon.flow";

const WORK: Group = g(
    "Run",
    4,
    &[
        run("Run", Icon::Play, SimulationRun::Run),
        run("Pause", Icon::Pause, SimulationRun::Pause),
        run("Step", Icon::Step, SimulationRun::Step),
        run("Reset", Icon::Undo, SimulationRun::Reset),
        run("Stop", Icon::Stop, SimulationRun::Stop),
        run("Speed", Icon::ChevronsRight, SimulationRun::Speed),
        run("simulation.ribbon.all_on", Icon::Connect, SimulationRun::AllOn),
        run("simulation.ribbon.all_off", Icon::Power, SimulationRun::AllOff),
    ],
    &[],
);
const FAULTS: Group = g(
    "Try a fault",
    3,
    &[
        run("Cut wire", Icon::Disconnect, SimulationRun::Cut),
        run("Supply lost", Icon::Connector, SimulationRun::SupplyLost),
        run("Mend all", Icon::Redo, SimulationRun::MendAll),
        run("simulation.ribbon.release_all", Icon::Select, SimulationRun::ReleaseAll),
    ],
    &[],
);
const SHOW: Group = g(
    "Show",
    2,
    &[
        run(FLOW, Icon::Flow, SimulationRun::Flow),
        run("Potentials", Icon::Line, SimulationRun::Potentials),
        run("Volts and amps", Icon::Number, SimulationRun::Figures),
        run("simulation.graph.title", Icon::Polyline, SimulationRun::Graph),
    ],
    &[],
);

const SETUP: Button = run("simulation.plc.setup", Icon::Gear, SimulationRun::Plc(PlcLinkRun::Setup));
const CONNECT: Button = run("commands.actions.connect", Icon::Connect, SimulationRun::Plc(PlcLinkRun::Connect));
const DISCONNECT: Button = run("agent.banner.disconnect", Icon::Disconnect, SimulationRun::Plc(PlcLinkRun::Disconnect));
const MATCH_SPEED: Button = run("simulation.plc.match_speed", Icon::Flow, SimulationRun::Plc(PlcLinkRun::MatchSpeed));
const READ_NAMES: Button = run("simulation.plc.read_names", Icon::Search, SimulationRun::Plc(PlcLinkRun::ReadNames));
const USE_NAMES: Button = run("simulation.plc.match_by_name", Icon::Checks, SimulationRun::Plc(PlcLinkRun::UseNames));
/// The caption of the group of the PLC link.
const LINK: &str = "simulation.plc.link";

/// Simulation ▸ Live.
const LIVE: &[Group] = &[WORK, FAULTS, SHOW, g(LINK, 1, &[SETUP, CONNECT, MATCH_SPEED], &[])];
/// The same while the trial is joined to a PLC.
pub const LIVE_JOINED: &[Group] = &[WORK, FAULTS, SHOW, g(LINK, 1, &[SETUP, DISCONNECT, MATCH_SPEED], &[])];

const THIS_TEST: Group = g(
    "simulation.ribbon.test",
    3,
    &[
        run("devices.renumber_dialog.new", Icon::Plus, SimulationRun::NewTest),
        run("commands.actions.copy", Icon::Duplicate, SimulationRun::CopyTest),
        run("commands.actions.delete", Icon::Delete, SimulationRun::DeleteTest),
    ],
    &[],
);
const TRY: Group = g(
    "simulation.ribbon.try",
    2,
    &[run("simulation.script.run", Icon::Play, SimulationRun::RunTest), run("simulation.ribbon.run_all", Icon::Checks, SimulationRun::RunAll)],
    &[],
);
const LOAD: Button = run("simulation.script.load", Icon::Folder, SimulationRun::LoadTests);
const SAVE: Button = run("simulation.script.save", Icon::Save, SimulationRun::SaveTest);
const SAVE_ALL: Button = run("simulation.ribbon.save_all", Icon::Share, SimulationRun::SaveAll);

/// Simulation ▸ Manage, on Tests.
const MANAGE: &[Group] = &[
    THIS_TEST,
    TRY,
    g("developer.debugger.file", 1, &[LOAD, SAVE, SAVE_ALL, run("pages.add_page.add_to_project", Icon::NewPage, SimulationRun::AddToProject)], &[]),
];

/// The same on Results.
pub const MANAGE_RESULTS: &[Group] = &[
    TRY,
    g(
        "developer.debugger.file",
        1,
        &[
            run("simulation.export.title", Icon::WorkspaceRelease, SimulationRun::ExportTests),
            run("simulation.script.save_result", Icon::Save, SimulationRun::SaveResult),
        ],
        &[],
    ),
];

/// The same on PLC.
pub const MANAGE_PLC: &[Group] = &[g(LINK, 1, &[SETUP, CONNECT, READ_NAMES, USE_NAMES], &[])];
/// The same on PLC while the trial is joined.
pub const MANAGE_PLC_JOINED: &[Group] = &[g(LINK, 1, &[SETUP, DISCONNECT, READ_NAMES, USE_NAMES], &[])];

/// The same on Settings.
pub const MANAGE_SETTINGS: &[Group] = &[THIS_TEST, TRY, g("developer.debugger.file", 1, &[LOAD, SAVE, SAVE_ALL], &[])];
