//! Actions that number devices and wires.

use super::*;

/// Numbering devices and wires.
pub(crate) const ACTIONS: &[Action] = &[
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
];
