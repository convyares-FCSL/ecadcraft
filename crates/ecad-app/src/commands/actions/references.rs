//! Actions of references, arrows and the lines that link symbols.

use super::*;

/// The wheels of an arrow, of a reference and of the line that links two symbols.
pub(crate) const WHEEL: &[Action] = &[
    slot(
        "arrow.head",
        "setprop",
        Params::Choose(Choices::ArrowHeads),
        "Arrow head",
        Icon::GoTo,
        &[(K::Aid, S::TopLeft), (K::Reference, S::TopLeft)],
        on_arrow,
    ),
    slot(
        "device.unlinksymbols",
        "unlinksymbols",
        Params::Id(IdOf::Representation),
        "Unlink symbols",
        Icon::Disconnect,
        &[(K::SymbolLink, S::BottomLeft)],
        write,
    ),
    slot(
        "reference.editname",
        "setprop",
        Params::App(App::EditBox(BoxOf::ReferenceName)),
        "Edit name",
        Icon::Edit,
        &[(K::Aid, S::Top), (K::Reference, S::Top)],
        on_arrow,
    ),
    slot(
        "reference.row",
        "",
        Params::App(App::ReferenceRow),
        "Show row",
        Icon::ShowRow,
        &[(K::Aid, S::BottomRight), (K::Reference, S::BottomRight)],
        ok,
    ),
    slot(
        "reference.goto",
        "refgoto",
        Params::Id(IdOf::Source),
        "Go to the other end",
        Icon::GoTo,
        &[(K::Reference, S::Right), (K::Aid, S::Right)],
        ok,
    ),
    slot(
        "reference.preview",
        "",
        Params::App(App::PreviewReference),
        "Preview",
        Icon::Eye,
        &[(K::Reference, S::TopRight), (K::Aid, S::TopRight)],
        ok,
    ),
];

/// Its commands that no action shows, each with the reason.
pub(crate) const PROGRAMMATIC_ONLY: &[(&str, &str)] = &[("references", "a read for agents")];
