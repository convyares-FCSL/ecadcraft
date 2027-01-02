//! Actions of terminals and their strips.

use super::*;

/// The tools of the Terminal group, and the Terminal manager.
pub(crate) const TOOLS: &[Action] = &[
    tool("place.terminal_block", "terminalblocks", "Terminal", Icon::TerminalBlockPin, ToolGroup::TerminalBlock, 0, &["place terminals", "strip"]),
    // The same tool: a line across wires puts one terminal on each wire it crosses.
    tool(
        "place.terminal_blocks",
        "terminalblocks",
        "Terminals across wires",
        Icon::TerminalBlock,
        ToolGroup::TerminalBlock,
        1,
        &["terminals", "across", "row of terminals"],
    ),
    tool(
        "terminal_block.jumper_bar",
        "jumperbar",
        "Draw a jumper bar",
        Icon::Connect,
        ToolGroup::TerminalBlock,
        2,
        &["jumper bar", "jumper", "terminal"],
    ),
    Action {
        params: Params::App(App::SwapTerminal),
        ..tool(
            "terminal_block.swap",
            "stripposition",
            "Swap top and bottom",
            Icon::Mirror,
            ToolGroup::TerminalBlock,
            3,
            &["swap", "turn over", "terminal", "clamp"],
        )
    },
    // The Terminals table, where a row is dragged to its place.
    group_app(
        "terminal_block.reorder",
        "",
        App::TerminalStripRow,
        "Reorder the strip…",
        Icon::Move,
        Some((ToolGroup::TerminalBlock, 4)),
        &["reorder", "strip", "drag"],
        ok,
    ),
    group_app(
        "terminal_block.renumber",
        "renumber",
        App::Renumber,
        "Renumber…",
        Icon::Number,
        Some((ToolGroup::TerminalBlock, 5)),
        &["renumber terminals"],
        ok,
    ),
    // The Terminal flyout's foot (not one of its tools): the Terminal manager, Project ▸ Terminals.
    group_app("terminal_block.manager", "", App::TerminalStripRow, "Terminal manager", Icon::ShowRow, None, &["terminal plan", "strips"], ok),
];

/// A terminal's wheel.
pub(crate) const WHEEL: &[Action] = &[
    slot(
        "terminal_block.label",
        "terminalblocklabel",
        Params::App(App::EditBox(BoxOf::TerminalLabel)),
        "Edit label",
        Icon::Edit,
        &[(K::TerminalBlock, S::Top)],
        write,
    ),
    slot("terminal_block.jumper", "jumperbar", Params::StartAt, "Jumper bar", Icon::Connect, &[(K::TerminalBlock, S::TopRight)], write),
    slot(
        "terminal_block.plan",
        "stripplan",
        Params::App(App::TerminalStripPlan),
        "Go to strip plan",
        Icon::GoTo,
        &[(K::TerminalBlock, S::Right)],
        ok,
    ),
    slot("terminal_block.row", "", Params::App(App::TerminalStripRow), "Show row", Icon::ShowRow, &[(K::TerminalBlock, S::BottomRight)], ok),
    // The wheel has one of the two: what the terminal does not do now.
    slot(
        "terminal_block.newnumber",
        "setprop",
        Params::App(App::NewNumberAfter(true)),
        "New number after",
        Icon::Number,
        &[(K::TerminalBlock, S::TopLeft)],
        write,
    ),
    slot("terminal_block.onenumber", "setprop", Params::App(App::NewNumberAfter(false)), "One number through", Icon::Number, &[], write),
    slot("terminal_block.accessory", "accessory", Params::StartAt, "Accessory", Icon::TerminalBlock, &[], write),
    // On a jumper bar's line only ([`wheel_for`]).
    Action {
        id: "jumper.hide",
        command: "jumperbar",
        params: Params::Id(IdOf::HideJumperBar),
        label: "Hide jumper bar",
        icon: Icon::Eye,
        group: None,
        wheel: &[],
        key: None,
        search: &[],
        searchable: false,
        enabled: write,
    },
];

/// What a strip is fitted with.
pub(crate) const STRIP: &[Action] = &[
    search_only(
        "terminal_block.accessorytool",
        "accessory",
        Params::Start,
        "Strip accessory",
        Icon::TerminalBlock,
        &["endplate", "partition", "marker"],
    ),
    search_only("terminal_block.toposition", "toposition", Params::Id(IdOf::Device), "Make strip position", Icon::TerminalBlock, &["fuse terminal"]),
];

/// Its commands that no action shows, each with the reason.
pub(crate) const PROGRAMMATIC_ONLY: &[(&str, &str)] = &[
    ("terminaltype", "typed, and for agents: a type of the project has no window yet"),
    ("strip", "the Device panel's Terminals offered, Markers per card and Jumper bar length rows run it on a strip"),
    (
        "strippart",
        "the Device panel's strip part rows and a terminal's Properties run it on a strip, Settings \u{25b8} Terminals and connectors on the project",
    ),
    ("strippaste", "Terminals ▸ Strips: Ctrl+V in the table, and the ribbon's Paste"),
    ("placebyrule", "Terminals ▸ Strips: the ribbon's Place by rule, and the Checks row's Place them"),
    ("stripends", "Terminals ▸ Strips: the ticks End stop, start; End stop, end; and End plate of a strip's row"),
    ("todevice", "Terminals ▸ Strips: the ribbon's Promote on a fuse terminal, and its menu's Make it a device"),
    ("stripnew", "Terminals ▸ Strips: the ribbon's New strip"),
];
