//! What Ctrl+Space finds of Simulation.

use super::*;
use crate::commands::ribbon::{PlcLinkRun, SimulationRun};

/// The PDF of what came of the tests: from anywhere it leads to Results, where it is chosen what goes in. The setup of the PLC link and
/// joining the trial lead to Simulation too.
pub(crate) const ACTIONS: &[Action] = &[
    group_app(
        "simulation.export",
        "",
        App::Simulation(SimulationRun::ExportTests),
        "Export PDF of the test results",
        Icon::WorkspaceRelease,
        None,
        &["simulation", "report", "print"],
        ok,
    ),
    group_app(
        "simulation.plc.setup",
        "",
        App::Simulation(SimulationRun::Plc(PlcLinkRun::Setup)),
        "Set up the PLC link",
        Icon::Gear,
        None,
        &["simulation", "plc", "twincat", "ads"],
        ok,
    ),
    group_app(
        "simulation.plc.connect",
        "",
        App::Simulation(SimulationRun::Plc(PlcLinkRun::Connect)),
        "Connect the simulation to the PLC",
        Icon::Connect,
        None,
        &["simulation", "plc", "twincat", "ads"],
        ok,
    ),
];
