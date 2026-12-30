//! Actions of panel layout pages and enclosures.

use super::*;
use crate::commands::ribbon::PanelsRun;
use ecad_electrical::panel::commands::LookOrNone;
use ecad_model::objects::panel_labels::LabelShows;

/// A panel layout page's groups: footprints from the list, rails and trunking by type, cut-outs and
/// dimensions; and the wheels of a footprint, a panel item and an enclosure.
pub(crate) const ACTIONS: &[Action] = &[
    tool("panel.place", "placefootprint", "Place from list", Icon::Pin, ToolGroup::PanelDevice, 0, &["footprint", "place", "panel", "not in panel"]),
    with(
        "panel.place_tag",
        "placefootprint",
        &["Tag"],
        "Place by tag\u{2026}",
        Icon::Search,
        ToolGroup::PanelDevice,
        1,
        &["footprint", "place", "tag"],
    ),
    with("panel.rail.ts35x7_5", "rail", &["PRofile", "ts35x7.5"], "TS35 \u{d7} 7.5", Icon::Line, ToolGroup::Rail, 0, &["rail", "din"]),
    with("panel.rail.ts35x15", "rail", &["PRofile", "ts35x15"], "TS35 \u{d7} 15", Icon::Line, ToolGroup::Rail, 1, &["rail", "din"]),
    with("panel.rail.ts15", "rail", &["PRofile", "ts15"], "TS15", Icon::Line, ToolGroup::Rail, 2, &["rail", "din"]),
    with("panel.trunking.slotted", "trunking", &["Type", "slotted"], "Slotted", Icon::Rectangle, ToolGroup::Trunking, 0, &["trunking", "duct"]),
    with("panel.trunking.closed", "trunking", &["Type", "closed"], "Closed", Icon::Rectangle, ToolGroup::Trunking, 1, &["trunking", "duct"]),
    with("panel.trunking.tray", "trunking", &["Type", "tray"], "Tray", Icon::Rectangle, ToolGroup::Trunking, 2, &["trunking", "duct", "tray"]),
    with("panel.cutout.rect", "cutout", &["Rectangle"], "Rectangle", Icon::Rectangle, ToolGroup::CutOut, 0, &["cut-out", "hole", "fan"]),
    with("panel.cutout.round", "cutout", &["ROund"], "Round", Icon::Circle, ToolGroup::CutOut, 1, &["cut-out", "hole", "push button"]),
    Action {
        search: &["fitted plate", "gland plate", "connector plate", "mounting plate"],
        ..slot("panel.fitted_plate", "fittedplate", Params::Start, "Fitted plate", Icon::Rectangle, &[], write)
    },
    Action {
        search: &["busbar", "comb busbar", "lay busbar"],
        ..slot("panel.busbar", "panelbusbar", Params::Start, "Comb busbar", Icon::Connect, &[], write)
    },
    Action { search: &["note", "panel note", "rail note"], ..slot("panel.note", "panelnote", Params::Start, "Note", Icon::Edit, &[], write) },
    with("panel.dimension.h", "dimension", &["Horizontal"], "Horizontal", Icon::Polyline, ToolGroup::Dimension, 0, &["dimension", "measure"]),
    with("panel.dimension.v", "dimension", &["Vertical"], "Vertical", Icon::Polyline, ToolGroup::Dimension, 1, &["dimension", "measure"]),
    Action {
        searchable: false,
        ..slot("footprint.edittag", "setprop", Params::App(App::EditBox(BoxOf::DeviceTag)), "Edit tag", Icon::Edit, &[(K::Footprint, S::Top)], write)
    },
    panel_label("footprint.showtag", "Show tag", LabelShows::Tag, LookOrNone::Inline),
    panel_label("footprint.hidetag", "Hide tag", LabelShows::Tag, LookOrNone::None),
    panel_label("footprint.showbomref", "Show BOM ref", LabelShows::BomRef, LookOrNone::Balloon),
    panel_label("footprint.hidebomref", "Hide BOM ref", LabelShows::BomRef, LookOrNone::None),
    Action {
        search: &["butt", "gaps", "rail"],
        ..slot("footprint.closeup", "closeup", Params::App(App::CloseUp), "Close up", Icon::Collapse, &[(K::Footprint, S::TopLeft)], write)
    },
    // The wheel has the one that fits the item.
    Action {
        searchable: false,
        ..slot("panelitem.editlength", "", Params::App(App::EditBox(BoxOf::PanelLength)), "Edit length", Icon::Edit, &[(K::PanelItem, S::Top)], write)
    },
    Action { searchable: false, ..slot("panelitem.editsize", "", Params::App(App::EditBox(BoxOf::PanelSize)), "Edit size", Icon::Edit, &[], write) },
    Action {
        searchable: false,
        ..slot("panelitem.row", "", Params::App(App::PartRow), "Show row", Icon::ShowRow, &[(K::PanelItem, S::BottomRight)], ok)
    },
    Action {
        searchable: false,
        ..slot("panelitem.drilling", "", Params::App(App::DrillingDrawing), "Drilling drawing", Icon::GoTo, &[(K::PanelItem, S::Right)], ok)
    },
    slot("panel.move", "panelmove", Params::StartAt, "Move", Icon::Move, &[(K::Footprint, S::Left), (K::PanelItem, S::Left)], write),
    slot("panel.rotate", "panelrotate", Params::StartAt, "Rotate", Icon::Rotate, &[(K::Footprint, S::TopRight), (K::PanelItem, S::TopRight)], write),
    slot("panel.copy", "panelcopy", Params::StartAt, "Copy", Icon::Duplicate, &[(K::PanelItem, S::TopLeft)], write),
    slot("panel.array", "panelarray", Params::StartAt, "Array on panel", Icon::DeviceGrid, &[], write),
    slot("footprint.goto", "contacts", Params::App(App::GotoOther), "Go to drawing", Icon::GoTo, &[(K::Footprint, S::Right)], has_other),
    slot("footprint.remove", "removefootprint", Params::StartAt, "Remove from panel", Icon::Delete, &[(K::Footprint, S::BottomLeft)], write),
    slot("panelitem.delete", "deletepanelitem", Params::StartAt, "Delete", Icon::Delete, &[(K::PanelItem, S::BottomLeft)], write),
    Action {
        id: "enclosure.delete",
        command: "deleteenclosure",
        params: Params::App(App::DeleteEnclosure),
        label: "Delete enclosure",
        icon: Icon::Delete,
        group: None,
        wheel: &[(K::Enclosure, S::BottomLeft)],
        key: None,
        search: &["remove panel", "delete cabinet", "layout page"],
        searchable: true,
        enabled: write,
    },
];

/// The link to a 3D program: the panel layout page's 3D layout section and the drawing's Drawing from 3D
/// section do the same with fields.
pub(crate) const FROM_3D: &[Action] = &[
    Action {
        id: "panel.export3d",
        command: "panelexport",
        params: Params::App(App::Template),
        label: "Export for 3D",
        icon: Icon::Share,
        group: None,
        wheel: &[],
        key: None,
        search: &["export 3d", "3d", "panel exchange"],
        searchable: true,
        enabled: ok,
    },
    search_only(
        "panel.update3d",
        "panelfrom3d",
        Params::App(App::Panels(PanelsRun::UpdateFrom3d)),
        "Update from 3D",
        Icon::History,
        &["update from 3d", "3d", "solidcraft"],
    ),
    search_only("panel.detach3d", "paneldetach", Params::App(App::Panels(PanelsRun::Detach)), "Detach from 3D", Icon::Disconnect, &["detach", "3d"]),
    search_only("panel.follow3d", "panelfollow", Params::App(App::Panels(PanelsRun::Follow)), "Follow 3D again", Icon::Connect, &["follow", "3d"]),
];

/// Its commands that no action shows, each with the reason.
pub(crate) const PROGRAMMATIC_ONLY: &[(&str, &str)] = &[
    ("enclosure", "New page \u{25b8} Panel layout makes one; its Properties change it, its Heat section what is typed of its heat"),
    ("panelautoplace", "Layout \u{25b8} Auto place"),
    ("panelfrom3dinfo", "a read, for commands and agents"),
];
