//! The commands of the lists and the parts list.

/// Its commands that no action shows, each with the reason.
pub(crate) const PROGRAMMATIC_ONLY: &[(&str, &str)] = &[
    ("bom", "Release and Devices ▸ Parts list"),
    ("labels", "Release ▸ Labels"),
    ("reports", "Devices ▸ Parts list"),
    ("importlist", "Import on Devices ▸ Devices, Wiring ▸ Wires and Wiring ▸ Cables, and Project ▸ PLC ▸ Slot ▸ Import"),
    ("bomitem", "Devices ▸ Parts list and Purchase list: Add item"),
    ("bomplace", "Devices ▸ Parts list and Purchase list: a row dragged, its Item typed, or its menu"),
    ("bomgroup", "Devices ▸ Parts list and Purchase list: New group, and the menu of a group's heading"),
    ("bought", "Devices ▸ Parts list and Purchase list: the Unit and Pack size cells"),
    ("bomorder", "Devices ▸ Parts list: the Order qty cell's list"),
    ("report", "Wiring ▸ Wires ▸ Update page, and the Properties of a report page"),
    ("reportremove", "typed, and for agents"),
    ("bomsetup", "Devices ▸ Parts list ▸ BOM setup…"),
    ("partfield", "Devices ▸ Parts list: a part's field typed on the purchase list, and Checks' Use … for all"),
];
