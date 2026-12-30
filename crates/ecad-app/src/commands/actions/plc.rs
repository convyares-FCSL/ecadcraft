//! Actions of PLC nodes, slots and channels.

use super::*;

/// The first tools of the PLC group: a slot, the node overview and a detail page.
pub(crate) const TOOLS: &[Action] = &[
    tool("place.plc_slot", "plcplace", "PLC", Icon::Plc, ToolGroup::Plc, 0, &["plc", "slot", "node", "card", "input", "output"]),
    group_app("plc.nodes", "", App::PlcNodes, "PLC nodes and slots", Icon::Devices, Some((ToolGroup::Plc, 1)), &["plc", "rack", "racks"], ok),
    group_app("plc.page", "plcpage", App::Template, "Detail page…", Icon::NewPage, Some((ToolGroup::Plc, 2)), &["plc", "slot page", "detail"], write),
];

/// The slot commands, found with Ctrl+Space until a slot has a wheel.
pub(crate) const SLOT: &[Action] = &[
    group_app(
        "plc.slot_number",
        "plcslot",
        App::Template,
        "Slot…",
        Icon::Devices,
        Some((ToolGroup::Plc, 3)),
        &["plc", "rack", "card", "plc slot", "move slot"],
        write,
    ),
    group_app(
        "plc.channels",
        "plcchannels",
        App::Template,
        "Channel…",
        Icon::Connect,
        Some((ToolGroup::Plc, 4)),
        &["plc", "channel", "place channels", "fence", "spare", "remaining"],
        write,
    ),
];

/// A channel's data and its address.
pub(crate) const CHANNEL: &[Action] = &[
    search_only("plc.channel", "plcchannel", Params::App(App::Template), "Channel data", Icon::Edit, &["plc", "channel", "description", "pin"]),
    search_only("plc.address", "plcaddress", Params::App(App::Template), "PLC addresses", Icon::Number, &["plc", "address", "fix addresses", "pin"]),
];

/// Its commands that no action shows, each with the reason.
pub(crate) const PROGRAMMATIC_ONLY: &[(&str, &str)] = &[
    ("plcoverview", "Draw ▸ Home ▸ PLC with Node chosen at Place"),
    ("plcterminals", "a slot's Properties set its terminals"),
    ("networkconnection", "Properties' Network connections section adds, changes and removes them"),
    ("networkcable", "a port's Cable to list in Properties' Network connections section joins two ports"),
    ("plcnodes", "a read; Lists ▸ PLC draws its tiles"),
    ("iolist", "a read; Lists ▸ PLC shows it"),
    // Project ▸ PLC's card header, Compare and Import tags.
    ("plcmakevariables", "Project ▸ PLC ▸ Make PLC variables"),
    ("plcexport", "Project ▸ PLC ▸ Export PLC variables"),
    ("plcimport", "Project ▸ PLC ▸ Import PLC variables"),
    ("plctype", "Project ▸ PLC ▸ the slot's PLC type in Properties"),
    ("plcadd", "Project ▸ PLC ▸ Add node, Add slot and a free slot's Add a slot"),
];
