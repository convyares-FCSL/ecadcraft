//! Actions of wires, their ends and their numbers.

use super::*;
use ecad_electrical::wires::commands::label_form::FormWord;

/// The Wire tool.
pub(crate) const WIRE: &[Action] = &[tool("wire.tool", "wire", "Wire", Icon::Wire, ToolGroup::Wire, 0, &["draw wire", "conductor"])];

/// The rest of the Wire group.
pub(crate) const TOOLS: &[Action] = &[
    tool(
        "wire.multi",
        "multiwire",
        "Multi-wire",
        Icon::WireSet,
        ToolGroup::Wire,
        1,
        &["multiple wires", "several wires", "parallel", "bus", "three phase", "3 phase", "3P", "1P+N", "DC"],
    ),
    tool("wire.bridge", "bridge", "Bridge", Icon::Connect, ToolGroup::Wire, 2, &["wire between terminals"]),
    // One tool for a wire and a cable: it stands in both ribbon groups, and what is clicked says which.
    tool(
        "reference.add",
        "addreference",
        "Add reference",
        Icon::GoTo,
        ToolGroup::Wire,
        3,
        &["cross-reference", "continue", "continuation", "off-page", "cable from reference", "arrow", "other page", "to", "from"],
    ),
    tool(
        "wire.potentialline",
        "potentialline",
        "Potential",
        Icon::Line,
        ToolGroup::Wire,
        4,
        &["draw a potential", "rail", "supply line", "bus", "24V", "L1"],
    ),
    tool("wire.turn", "wireorder", "Turn", Icon::Rotate, ToolGroup::Wire, 5, &["wire order", "tee", "T", "which way a wire goes"]),
];

/// The wheels of a wire and of a wire's end.
pub(crate) const WHEEL: &[Action] = &[
    Action {
        search: &["wire tag", "wire number", "change", "rename", "type"],
        ..slot("wire.editnumber", "wirenumber", Params::StartAt, "Edit number", Icon::Number, &[(K::Wire, S::Top)], write)
    },
    slot(
        "wire.addtocable",
        "cableadd",
        Params::IdOrChoose(IdOf::Conductors, Choices::Cables),
        "Add to cable",
        Icon::Cable,
        &[(K::Wire, S::TopRight)],
        write,
    ),
    slot("wire.row", "", Params::App(App::WireRow), "Show row", Icon::ShowRow, &[(K::Wire, S::BottomRight), (K::WireEnd, S::BottomRight)], ok),
    slot("wire.net", "net", Params::App(App::ShowNet), "Show net", Icon::GoTo, &[(K::Wire, S::Right), (K::WireEnd, S::Right)], ok),
    slot(
        "wire.delete",
        "ecaddelete",
        Params::Id(IdOf::Electrical),
        "Delete",
        Icon::Delete,
        &[(K::Wire, S::BottomLeft), (K::WireEnd, S::BottomLeft), (K::Cable, S::BottomLeft)],
        write,
    ),
    slot("wire.potential", "potential", Params::Choose(Choices::Potentials), "Set potential", Icon::Wire, &[(K::Wire, S::TopLeft)], write),
    // The wheel has one of the two: what the number is not now.
    slot(
        "wire.inline",
        "wirelabelform",
        Params::App(App::NumberForm(Some(FormWord::Inline))),
        "Inline",
        Icon::TextSlot,
        &[(K::Wire, S::Left)],
        write,
    ),
    slot("wire.above", "wirelabelform", Params::App(App::NumberForm(Some(FormWord::Above))), "Above", Icon::Text, &[], write),
    slot("wire.formassetting", "wirelabelform", Params::App(App::NumberForm(Some(FormWord::Setting))), "As the setting", Icon::Text, &[], write),
    slot("wireend.connect", "connect", Params::StartAt, "Connect", Icon::Connect, &[(K::WireEnd, S::Top)], write),
    slot("wireend.disconnect", "disconnect", Params::Id(IdOf::End), "Disconnect", Icon::Disconnect, &[(K::WireEnd, S::TopRight)], write),
];

/// A busbar from the wires picked.
pub(crate) const BUSBAR: &[Action] =
    &[search_only("wire.busbar", "busbar", Params::App(App::MakeBusbar), "Make busbar", Icon::Connect, &["busbar", "comb busbar", "bar"])];

/// A wire's ends, and keeping, turning and freeing its number.
pub(crate) const ENDS_AND_NUMBERS: &[Action] = &[
    search_only("wire.jointool", "joinwires", Params::Start, "Join wires", Icon::Junction, &["repair"]),
    search_only("wire.connecttool", "connect", Params::Start, "Connect", Icon::Connect, &["attach"]),
    search_only("wire.disconnecttool", "disconnect", Params::Start, "Disconnect", Icon::Disconnect, &["detach"]),
    search_only("point.notused", "pointnotused", Params::Start, "Not used", Icon::Close, &["connection point", "spare", "unused", "no connection"]),
    search_only(
        "wire.fix",
        "fixwirenumbers",
        Params::App(App::FixWires(true)),
        "Fix number",
        Icon::Number,
        &["wire tag", "wire number", "keep", "lock"],
    ),
    search_only(
        "wire.turnnumber",
        "wirelabelform",
        Params::App(App::NumberForm(None)),
        "Above / Inline",
        Icon::TextSlot,
        &["wire tag", "wire number", "label form", "in line", "swap"],
    ),
    search_only(
        "wire.free",
        "fixwirenumbers",
        Params::App(App::FixWires(false)),
        "Free number",
        Icon::Number,
        &["wire tag", "wire number", "release"],
    ),
];

/// A wire's number at another place.
pub(crate) const COPY_NUMBER: &[Action] = &[
    search_only(
        "wire.numberagain",
        "textplace",
        Params::StartWith(&["Another"]),
        "Copy number",
        Icon::Number,
        &["wire number at another place", "show number again", "second number"],
    ),
    // The same from a wire's wheel: the copy goes where the wheel opened.
    Action { searchable: false, ..search_only("wire.copynumberhere", "textplace", Params::Id(IdOf::CopyNumber), "Copy number", Icon::Number, &[]) },
];

/// The order wires run in.
pub(crate) const ORDER: &[Action] =
    &[search_only("wire.order", "showwireorder", Params::Start, "Show wire order", Icon::Number, &["order", "sequence", "run"])];

/// Its commands that no action shows, each with the reason.
pub(crate) const PROGRAMMATIC_ONLY: &[(&str, &str)] = &[
    ("wiresize", "the sizes of a wire type are set by command so far; Settings ▸ Wire types has no list of them yet"),
    ("renamepotential", "Wiring \u{25b8} Potentials: editing a name runs it"),
    ("wiretype", "the wire inspector's Wire type row"),
    ("nets", "a read for agents"),
    ("wiresettings", "Settings ▸ Wires and cables, and Wiring ▸ Potentials"),
    ("wirelist", "Release and Lists ▸ Reports"),
    ("wiretypes", "Release and Lists ▸ Reports"),
];
