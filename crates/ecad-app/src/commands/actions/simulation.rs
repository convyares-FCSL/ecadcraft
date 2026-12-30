//! What Ctrl+Space finds of Simulation.

use super::*;
use crate::commands::ribbon::SimulationRun;

/// The PDF of what came of the tests: from anywhere it leads to Results, where it is chosen what goes in.
pub(crate) const ACTIONS: &[Action] = &[group_app(
    "simulation.export",
    "",
    App::Simulation(SimulationRun::ExportTests),
    "Export PDF of the test results",
    Icon::WorkspaceRelease,
    None,
    &["simulation", "report", "print"],
    ok,
)];
