//! The View tab, one and the same in every workspace.

use super::*;

/// The panels at the side of the window, by message id: in English they share **Panels** with the cabinets, in French and
/// German they do not.
pub(crate) const SIDE_PANELS: &str = "shell.ribbon.side_panels";

/// Every workspace's View tab.
pub(crate) const VIEW: &[Group] = &[
    g(
        "Display",
        4,
        &[
            b("Grid", Icon::Grid, None, Run::Shell(ShellRun::Mode("grid"))),
            b("Snap", Icon::Snap, None, Run::Shell(ShellRun::Mode("snap"))),
            b("Ortho", Icon::Ortho, None, Run::Shell(ShellRun::Mode("ortho"))),
            b("Points", Icon::ConnectionPoint, None, Run::Shell(ShellRun::Mode("points"))),
            early("Show hidden text", Icon::Eye, Run::Shell(ShellRun::Mode("hiddentext"))),
        ],
        &[],
    ),
    g(
        SIDE_PANELS,
        3,
        &[
            b(SIDE_PANELS, Icon::Properties, None, Run::Shell(ShellRun::SidePanels)),
            b("Checks", Icon::Checks, Some("check.checks"), Run::Shell(ShellRun::Checks)),
            b("Filters", Icon::Filter, None, Run::Shell(ShellRun::Filters)),
        ],
        &[],
    ),
    g(
        "Measure",
        3,
        &[
            b("Distance", Icon::Polyline, Some("measure.distance"), Run::Action("measure.distance")),
            b("Area", Icon::Rectangle, Some("measure.area"), Run::Action("measure.area")),
        ],
        &[],
    ),
    g(
        "Navigate",
        2,
        &[
            b("Zoom to selection", Icon::Search, Some("zoom_selection"), Run::Shell(ShellRun::ZoomSelection)),
            b("Fit", Icon::Fit, Some("fit"), Run::Shell(ShellRun::Fit)),
        ],
        &[],
    ),
    g("Editors", 1, &[b("Split", Icon::Table, None, Run::Shell(ShellRun::Split))], &[]),
];
