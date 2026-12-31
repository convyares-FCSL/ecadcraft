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
    /// Keep the test in the project, or save a changed one there. On Settings: those.
    AddToProject,
    /// Take it out of the project again. It stays on this computer.
    TakeOut,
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
    /// Reach the PLC, read the names of its variables, and match the channels to them.
    Connect,
    Disconnect,
    /// Have the values go both ways, and begin a trial where there is none; or no more.
    Live,
    /// Go as fast as the PLC really does, or at the speed that was set again.
    MatchSpeed,
}

impl PlcLinkRun {
    const fn reach(self) -> Reach {
        use Reach::Window;
        match self {
            PlcLinkRun::Setup => Window("only a person allows writing to a PLC, and only in this window"),
            PlcLinkRun::Connect | PlcLinkRun::Disconnect => {
                Window("reaches the person's own PLC from their window; iolist has the variable of each channel, and plcchannel sets it")
            }
            PlcLinkRun::Live | PlcLinkRun::MatchSpeed => {
                Window("joins the person's own trial on the page to their own PLC; an agent has no trial there, and tries the circuit with simulate")
            }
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
            SimulationRun::TakeOut => Reach::Command("removetest"),
            SimulationRun::AddToProject => Reach::Command("addtest"),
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
const PLC_LIVE: Button = run("simulation.plc.live", Icon::Play, SimulationRun::Plc(PlcLinkRun::Live));
/// The caption of the group of the PLC link.
const LINK: &str = "simulation.plc.link";
/// The link in the PLC workspace, where it is for the names alone.
pub(super) const LINK_FOR_NAMES: Group = g(LINK, 1, &[SETUP, CONNECT], &[]);
/// The same while a PLC is connected.
pub(super) const LINK_FOR_NAMES_JOINED: Group = g(LINK, 1, &[SETUP, DISCONNECT], &[]);

/// Simulation ▸ Live.
const LIVE: &[Group] = &[WORK, FAULTS, SHOW, g(LINK, 1, &[SETUP, CONNECT, PLC_LIVE, MATCH_SPEED], &[])];
/// The same while a PLC is connected.
pub const LIVE_JOINED: &[Group] = &[WORK, FAULTS, SHOW, g(LINK, 1, &[SETUP, DISCONNECT, PLC_LIVE, MATCH_SPEED], &[])];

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
const ADD_TO_PROJECT: Button = run("pages.add_page.add_to_project", Icon::NewPage, SimulationRun::AddToProject);
const TAKE_OUT: Button = run("simulation.tests.take_out", Icon::Minus, SimulationRun::TakeOut);
const SAVE_ALL: Button = run("simulation.ribbon.save_all", Icon::Share, SimulationRun::SaveAll);

/// Simulation ▸ Manage, on Tests.
const MANAGE: &[Group] = &[THIS_TEST, TRY, g("developer.debugger.file", 1, &[LOAD, SAVE, SAVE_ALL, ADD_TO_PROJECT, TAKE_OUT], &[])];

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
pub const MANAGE_PLC: &[Group] = &[g(LINK, 1, &[SETUP, CONNECT, PLC_LIVE], &[])];
/// The same on PLC while one is connected.
pub const MANAGE_PLC_JOINED: &[Group] = &[g(LINK, 1, &[SETUP, DISCONNECT, PLC_LIVE], &[])];

/// The same on Settings.
pub const MANAGE_SETTINGS: &[Group] = &[THIS_TEST, TRY, g("developer.debugger.file", 1, &[LOAD, SAVE, SAVE_ALL, ADD_TO_PROJECT, TAKE_OUT], &[])];
