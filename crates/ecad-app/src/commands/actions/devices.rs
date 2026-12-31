//! Actions of devices, connectors and the tree of locations.

use super::*;
use crate::commands::ribbon::StructureRun;

/// The Symbol tool.
pub(crate) const SYMBOL: &[Action] =
    &[tool("place.symbol", "place", "Symbol", Icon::Place, ToolGroup::Device, 0, &["place symbol", "device", "coil", "contact"])];

/// Place ▸ Connector; Device ▸ Connector.
pub(crate) const CONNECTOR: &[Action] = &[tool(
    "place.connector",
    "connector",
    "Connector",
    Icon::Connector,
    ToolGroup::Device,
    1,
    &["connector", "plug", "socket", "d-sub", "m12", "mated"],
)];

/// A device's wheel, and Properties on every wheel.
pub(crate) const WHEEL: &[Action] = &[
    // Beside Rotate or Flip, whichever the symbol does not have already.
    Action { search: &["fix in place"], ..slot("symbol.lock", "locksymbols", Params::App(App::Lock(true)), "Lock in place", Icon::Snap, &[], write) },
    slot("symbol.unlock", "locksymbols", Params::App(App::Lock(false)), "Unlock", Icon::Move, &[], write),
    slot("device.edittag", "deviceprops", Params::StartAt, "Edit tag", Icon::Edit, &[(K::Device, S::Top)], write),
    slot(
        "object.properties",
        "deviceprops",
        Params::App(App::Properties),
        "Properties",
        Icon::Properties,
        &[
            (K::Device, S::Bottom),
            (K::Text, S::Bottom),
            (K::Wire, S::Bottom),
            (K::WireEnd, S::Bottom),
            (K::Cable, S::Bottom),
            (K::TerminalBlock, S::Bottom),
            (K::Aid, S::Bottom),
            (K::Reference, S::Bottom),
            (K::SymbolLink, S::Bottom),
            (K::Footprint, S::Bottom),
            (K::PanelItem, S::Bottom),
            (K::Mixed, S::Bottom),
        ],
        ok,
    ),
    slot(
        "device.goto",
        "contacts",
        Params::App(App::GotoOther),
        "Go to contacts",
        Icon::GoTo,
        &[(K::Device, S::Right), (K::Text, S::Right)],
        has_other,
    ),
    slot(
        "device.row",
        "",
        Params::App(App::DeviceRow),
        "Show row",
        Icon::ShowRow,
        &[(K::Device, S::BottomRight), (K::Text, S::BottomRight), (K::Footprint, S::BottomRight)],
        ok,
    ),
    slot("device.delete", "devicedelete", Params::Id(IdOf::Device), "Delete device", Icon::Delete, &[(K::Device, S::BottomLeft)], write),
];

/// A device's symbols, and the moves in the tree of locations and functions.
pub(crate) const SYMBOLS_AND_STRUCTURE: &[Action] = &[
    search_only("component.addpoint", "addconnectionpoint", Params::Start, "Add connection point", Icon::Connect, &["terminal", "pin"]),
    search_only("device.mirrortable", "mirrormove", Params::Start, "Move contact table", Icon::Move, &["mirror table", "cross reference"]),
    search_only(
        "device.mainsymbol",
        "mainsymbol",
        Params::Id(IdOf::Representation),
        "Make main symbol",
        Icon::Devices,
        &["main symbol", "additional main symbol"],
    ),
    search_only(
        "structure.moveup",
        "designationmove",
        Params::App(App::Structure(StructureRun::MoveUp)),
        "Move up a level",
        Icon::Move,
        &["promote", "outdent", "location", "function", "structure"],
    ),
    search_only(
        "structure.moveunder",
        "designationmove",
        Params::App(App::Structure(StructureRun::MoveUnder)),
        "Move under the one above",
        Icon::Move,
        &["demote", "indent", "location", "function", "structure"],
    ),
];

/// Deleting, or setting one property of, any electrical object.
pub(crate) const OBJECT: &[Action] = &[
    search_only("device.deleteany", "ecaddelete", Params::App(App::Template), "Delete electrical object", Icon::Delete, &["remove"]),
    search_only("object.setprop", "setprop", Params::App(App::Template), "Set property", Icon::Properties, &["tag", "description"]),
];

/// A connector's pin.
pub(crate) const PIN: &[Action] = &[search_only(
    "connector.renamepin",
    "pinlabel",
    Params::App(App::RenamePin),
    "Rename pin",
    Icon::Edit,
    &["pinlabel", "connector pin", "pin name"],
)];

/// The mechanical link.
pub(crate) const LINK: &[Action] = &[
    // A mechanical link between symbols of one device: pick the one keeping the tag, then the others.
    search_only("device.linksymbols", "linksymbols", Params::StartWith(&[]), "Link symbols", Icon::Connect, &["mechanical link", "dashed line"]),
];

/// Properties and Delete as tools: the device is picked after.
pub(crate) const TOOLS: &[Action] = &[
    search_only(
        "device.propertiestool",
        "deviceprops",
        Params::Start,
        "Device properties",
        Icon::Properties,
        &["manufacturer", "part number", "maker"],
    ),
    search_only("device.deletetool", "devicedelete", Params::Start, "Delete device", Icon::Delete, &["remove"]),
];

/// Its commands that no action shows, each with the reason.
pub(crate) const PROGRAMMATIC_ONLY: &[(&str, &str)] = &[
    ("testpulse", "PLC \u{25b8} Channels and a slot's Test pulses; the device inspector's Connection points, a point's Test pulse"),
    ("poles", "the Checks screen: the buttons on a protective device with no poles marked"),
    ("subpart", "the device inspector's Part of and Name there fields set the same relation"),
    ("partset", "the device inspector's part fields run it with the manufacturer and part number together"),
    ("linkdevices", "the Device panel's Linked devices, Linked as and Link to"),
    ("unlinkdevices", "the Device panel's Linked devices, the cross on a row"),
    // The inspector's Location and Function rows, and
    // Settings ▸ Project's Functions and locations card.
    ("setlocation", "Inspector ▸ Device: Location rows"),
    ("conflicts", "The prompt strip's conflict list: Move and Leave"),
    ("setfunction", "Inspector ▸ Device: Function row"),
    ("designations", "Settings ▸ Project: Functions and locations"),
    ("designationadd", "Devices ▸ Structure: Add, and an entry's menu"),
    ("designationedit", "Devices ▸ Structure: a tag or description cell"),
    ("designationmerge", "Devices ▸ Structure: Merge into"),
    ("designationremove", "Devices ▸ Structure: Remove"),
    ("connectortype", "Save as type in the connector builder and in a connector's Properties"),
    ("deviceimages", "The Device card: Images"),
    ("devices", "a read; the Devices tab and Lists show it"),
    ("partline", "Parts in Draw's Device card, and Project ▸ Devices' right panel"),
    ("ecadduplicate", "Devices and Wiring ▸ Cables: the ribbon's Duplicate"),
];
