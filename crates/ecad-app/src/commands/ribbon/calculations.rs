//! Calculations' tabs: Power and Heat.

use super::devices::DEVICES;
use super::lists::EXPORT;
use super::*;
use crate::commands::reach::{self, Reach};

/// What a Calculations ribbon button does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CalcRun {
    /// Show the Inrush column.
    Inrush,
    /// Count groups of loads that are never all on at once.
    Diversity,
    /// Show only the sources above the warn level.
    AboveWarn,
    /// Go to the page the picked source is drawn on.
    GoPage,
    /// Go to the picked enclosure's panel layout page.
    GoPanel,
    /// Go to the picked source on its panel page.
    SourceOnPanel,
}

impl CalcRun {
    /// What an agent runs to do the same.
    pub(crate) const fn reach(self) -> Reach {
        use Reach::{Command, Window};
        match self {
            CalcRun::Inrush | CalcRun::Diversity => Command("power"),
            CalcRun::AboveWarn => Window("a filter of the shown rows; power answers every row with its level"),
            CalcRun::GoPage | CalcRun::GoPanel | CalcRun::SourceOnPanel => Window(reach::GO_TO),
        }
    }
}

/// The groups of `tab`.
pub(super) fn groups(tab: Tab) -> &'static [Group] {
    match tab {
        Tab::Power => POWER,
        Tab::Heat => HEAT,
        _ => DEVICES,
    }
}

/// Every tab's groups.
pub(crate) const TABS: &[&[Group]] = &[POWER, HEAT];

/// Calculations ▸ Power: where to go, what the table counts and shows, then the tables' own.
const POWER: &[Group] = &[
    g(
        "Go to",
        3,
        &[
            b("Its page", Icon::GoTo, None, Run::Shell(ShellRun::Calc(CalcRun::GoPage))),
            b("In Panels", Icon::Rectangle, None, Run::Shell(ShellRun::Calc(CalcRun::SourceOnPanel))),
        ],
        &[],
    ),
    g(
        "Show",
        4,
        &[
            b("Inrush", Icon::Eye, None, Run::Shell(ShellRun::Calc(CalcRun::Inrush))),
            b("Diversity", Icon::Number, None, Run::Shell(ShellRun::Calc(CalcRun::Diversity))),
            b("Above warn", Icon::Filter, None, Run::Shell(ShellRun::Calc(CalcRun::AboveWarn))),
        ],
        &[],
    ),
    CALC_DATA,
];

const CALC_DATA: Group = g("Data", 2, &[b("Columns", Icon::Table, None, Run::Shell(ShellRun::TableColumns)), EXPORT], &[]);

/// Calculations ▸ Heat: where to go, then the tables' own.
const HEAT: &[Group] = &[g("Go to", 3, &[b("In Panels", Icon::Rectangle, None, Run::Shell(ShellRun::Calc(CalcRun::GoPanel)))], &[]), CALC_DATA];
