//! Actions of cables and their cores.

use super::*;
use ecad_engine::cables::commands::ViewParam;

/// The tools of the Cable group.
pub(crate) const TOOLS: &[Action] = &[
    tool("cable.slash", "cableslash", "Cable", Icon::Cable, ToolGroup::Cable, 0, &["new cable"]),
    // Drawn on a cable's cores: a twist or a screen (Twist / Screen at its prompt).
    tool("cable.mark", "cablemark", "Cable mark (twist or screen)", Icon::Cable, ToolGroup::Cable, 1, &["twisted pair", "twist", "screen", "shield"]),
];

/// A cable's wheel.
pub(crate) const WHEEL: &[Action] = &[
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
];

/// How a cable is drawn.
pub(crate) const VIEW: &[Action] = &[search_only("cable.viewtool", "cableview", Params::Start, "Cable view", Icon::Eye, &["fan", "traditional"])];

/// A cable's look, its cores, its joins and the wires in it.
pub(crate) const CORES: &[Action] = &[
    search_only("cable.astext", "cableview", Params::CableView(ViewParam::Text), "Draw cable as text", Icon::Cable, &["no slash", "core text"]),
    search_only("cable.asslash", "cableview", Params::CableView(ViewParam::Traditional), "Draw cable with a slash", Icon::Cable, &["traditional"]),
    search_only("cable.corestool", "cablecore", Params::Start, "Core label", Icon::Number, &["core", "colour"]),
    search_only("cable.jointool", "cablefan", Params::Start, "Cable join", Icon::Junction, &["fan", "trunk"]),
    search_only("reference.gototool", "cablegoto", Params::Start, "Go to reference", Icon::GoTo, &["other end", "cross-reference"]),
    search_only("cable.add", "cableadd", Params::App(App::EditBox(BoxOf::IntoCable)), "Add to cable", Icon::Cable, &["group wires"]),
    search_only("wire.takeoffcable", "cabletakeoff", Params::Id(IdOf::Conductors), "Take off cable", Icon::Disconnect, &["remove from cable"]),
];

/// Its commands that no action shows, each with the reason.
pub(crate) const PROGRAMMATIC_ONLY: &[(&str, &str)] = &[
    ("customtype", "Custom on a cable's type and glands and on a wire's type: the boxes under it"),
    ("cablereferences", "a read for agents and tests; the cable wheel's go-to uses the references"),
    ("cablelist", "Release and Lists ▸ Reports"),
    ("cablecores", "Lists ▸ Reports"),
    // The cable manager on Wiring ▸ Cables.
    ("cablenew", "Wiring ▸ Cables: the ribbon's Add cable"),
    ("coreedit", "Wiring ▸ Cables: the ribbon's Pair, Group and Ungroup, and the menu of a core"),
    ("cableremove", "Wiring ▸ Cables: the ribbon's Remove (refused for a drawn cable)"),
];
