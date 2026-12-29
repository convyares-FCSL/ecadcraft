//! Simulation's tab, Live: running the circuit, trying a fault, and what is shown on the page.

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
    /// Open the list of how fast it goes.
    Speed,
    /// A click cuts a wire, or mends one, until this is pressed again.
    Cut,
    /// Open the list of what feeds the circuit, to take one away.
    SupplyLost,
    MendAll,
    /// The way the current goes.
    Flow,
    /// The colour of each potential.
    Potentials,
    /// Volts and amps on the lines.
    Figures,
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
            | SimulationRun::Speed
            | SimulationRun::Cut
            | SimulationRun::SupplyLost
            | SimulationRun::MendAll => {
                Window("the person's own trial on the page; an agent tries the circuit with simulate, which has a test to run")
            }
            SimulationRun::Flow | SimulationRun::Potentials | SimulationRun::Figures => {
                Window("what the page shows of the person's own trial; simulate answers states, volts and amps")
            }
        }
    }
}

/// The groups of Live.
pub(super) fn groups() -> &'static [Group] {
    LIVE
}

/// Every tab's groups.
pub(crate) const TABS: &[&[Group]] = &[LIVE];

const fn run(name: &'static str, icon: Icon, run: SimulationRun) -> Button {
    b(name, icon, None, Run::Shell(ShellRun::Simulation(run)))
}

/// By its id: in English it is the word of the flow in a pipe too.
const FLOW: &str = "simulation.ribbon.flow";

/// Simulation ▸ Live.
const LIVE: &[Group] = &[
    g(
        "Run",
        4,
        &[
            run("Run", Icon::Play, SimulationRun::Run),
            run("Pause", Icon::Pause, SimulationRun::Pause),
            run("Step", Icon::Step, SimulationRun::Step),
            run("Reset", Icon::Undo, SimulationRun::Reset),
            run("Stop", Icon::Stop, SimulationRun::Stop),
            run("Speed", Icon::ChevronsRight, SimulationRun::Speed),
        ],
        &[],
    ),
    g(
        "Try a fault",
        3,
        &[
            run("Cut wire", Icon::Disconnect, SimulationRun::Cut),
            run("Supply lost", Icon::Power, SimulationRun::SupplyLost),
            run("Mend all", Icon::Redo, SimulationRun::MendAll),
        ],
        &[],
    ),
    g(
        "Show",
        2,
        &[
            run(FLOW, Icon::Flow, SimulationRun::Flow),
            run("Potentials", Icon::Line, SimulationRun::Potentials),
            run("Volts and amps", Icon::Number, SimulationRun::Figures),
        ],
        &[],
    ),
];
