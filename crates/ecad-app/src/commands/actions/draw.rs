//! Actions of plain drawing: lines, images, boxes, texts and measuring.

use super::*;

/// The tools of the Draw, Location and Text groups, and what measures.
pub(crate) const TOOLS: &[Action] = &[
    tool("draw.line", "line", "Line", Icon::Line, ToolGroup::Draw, 0, &["geometry"]),
    tool("draw.polyline", "pline", "Polyline", Icon::Polyline, ToolGroup::Draw, 1, &["geometry"]),
    tool("draw.rectangle", "rectang", "Rectangle", Icon::Rectangle, ToolGroup::Draw, 2, &["geometry"]),
    tool("draw.circle", "circle", "Circle", Icon::Circle, ToolGroup::Draw, 3, &["geometry"]),
    tool("draw.arc", "arc", "Arc", Icon::Arc, ToolGroup::Draw, 4, &["geometry"]),
    tool("draw.image", "placeimage", "Image", Icon::Image, ToolGroup::Draw, 5, &["picture", "photo", "logo"]),
    Action {
        params: Params::App(App::Background),
        ..tool("draw.background", "underlay", "Background", Icon::NewPage, ToolGroup::Draw, 6, &["background drawing", "dxf", "import dxf"])
    },
    tool(
        "box.location",
        "locationbox",
        "Function and location box",
        Icon::LocationBox,
        ToolGroup::Location,
        0,
        &["location box", "function box", "location", "function", "+", "="],
    ),
    tool(
        "box.outline",
        "deviceoutline",
        "Device or PLC outline",
        Icon::Box,
        ToolGroup::Location,
        1,
        &["device outline", "plc outline", "frame", "boundary", "dash-dot"],
    ),
    tool("text.text", "text", "Text", Icon::Text, ToolGroup::Text, 0, &["free text", "note", "several lines"]),
    Action {
        group: Some((ToolGroup::Text, 1)),
        ..search_only(
            "text.find",
            "replacetext",
            Params::App(App::FindText),
            "Find and replace",
            Icon::Search,
            &["search text", "notes", "replace words"],
        )
    },
    Action { enabled: ok, ..search_only("measure.distance", "dist", Params::Start, "Distance", Icon::Polyline, &["measure", "length", "how far"]) },
    Action { enabled: ok, ..search_only("measure.area", "area", Params::Start, "Area", Icon::Rectangle, &["measure", "size", "perimeter"]) },
    tool("text.cloud", "revcloud", "Revision cloud", Icon::Cloud, ToolGroup::Text, 2, &["revision"]),
];

/// A text's wheel.
pub(crate) const TEXT_WHEEL: &[Action] = &[
    slot("text.edit", "", Params::App(App::EditText), "Edit", Icon::Edit, &[(K::Text, S::Top)], write),
    slot("text.hide", "showtext", Params::StartAt, "Hide", Icon::Eye, &[(K::Text, S::BottomLeft)], write),
    slot("text.align", "aligntags", Params::StartAt, "Align", Icon::TerminalBlock, &[(K::Text, S::TopLeft)], write),
    // On a hidden text, while hidden texts are shown.
    slot("text.show", "showtext", Params::StartAt, "Show", Icon::Eye, &[], write),
    Action {
        search: &["slide", "nudge", "shift", "tag position"],
        searchable: false,
        ..slot("text.scoot", "textplace", Params::StartWith(&["Straight"]), "Scoot", Icon::ChevronsRight, &[(K::Text, S::Left)], movable)
    },
    Action {
        search: &["back to automatic", "tag position"],
        ..slot("text.reset", "textplace", Params::StartWith(&["Reset"]), "Reset", Icon::Move, &[], movable)
    },
    slot("text.move", "textplace", Params::StartAt, "Move text", Icon::Move, &[], movable),
    slot("text.position", "textplace", Params::Choose(Choices::Anchors), "Position", Icon::Move, &[(K::Text, S::TopRight)], movable),
];

/// Showing and hiding a text.
pub(crate) const SHOW_TEXT: &[Action] = &[search_only("text.showhidetool", "showtext", Params::Start, "Show or hide text", Icon::Eye, &["hide tag"])];

/// Where a text stands.
pub(crate) const PLACE_TEXT: &[Action] = &[
    search_only(
        "text.aligntool",
        "aligntags",
        Params::Selected,
        "Align tags",
        Icon::TerminalBlock,
        &["line up", "level", "wire tag", "wire number", "device tag", "same height", "row"],
    ),
    search_only("text.movetool", "textplace", Params::Start, "Move text", Icon::Move, &["tag position"]),
];

/// The hidden texts, dimmed.
pub(crate) const HIDDEN_TEXT: &[Action] = &[search_only("text.hidden", "hiddentext", Params::Start, "Show hidden text", Icon::Eye, &["dimmed"])];

/// Its commands that no action shows, each with the reason.
pub(crate) const PROGRAMMATIC_ONLY: &[(&str, &str)] = &[
    ("showonpage", "Draw \u{25b8} Check \u{25b8} Show: Potential, Open ends and Representations run it"),
    ("modifytext", "The Device card on a picked text; by hand a double click, its grips and Move"),
    ("modifyshapes", "The Device card on picked shapes and the Page card on picked trunking runs and cut-outs: Fill, Bring to front, Send to back"),
    ("findtext", "a read; Find and replace lists the texts"),
    ("modifyplacedimage", "The Device card on a picked image; by hand its grips, Move and Rotate"),
    ("deleteplacedimage", "Delete on a picked image"),
    ("canvassheet", "the page of the theme in use, display only"),
    ("drawtable", "typed in the command window (no tool button yet); draws plain lines and texts"),
    ("pagetexts", "a read for agents"),
];
