//! Actions of symbols, images and title blocks.

use super::*;

/// The symbol builder, and finding and making symbols.
pub(crate) const SYMBOLS: &[Action] = &[
    Action {
        id: "symbol.edit",
        command: "",
        params: Params::App(App::EditSymbol),
        label: "Edit symbol",
        icon: Icon::Edit,
        group: None,
        wheel: &[(K::Device, S::TopLeft)],
        key: None,
        search: &["symbol builder", "change symbol"],
        searchable: true,
        enabled: ok,
    },
    Action {
        id: "symbol.make",
        command: "",
        params: Params::App(App::MakeSymbol),
        label: "Make symbol",
        // The selection wheel's Right slot goes somewhere: to the builder.
        icon: Icon::GoTo,
        group: None,
        wheel: &[(K::Mixed, S::Right)],
        key: None,
        search: &["symbol from selection", "symbol builder"],
        searchable: true,
        enabled: ok,
    },
    Action {
        id: "symbol.new",
        command: "",
        params: Params::App(App::NewSymbol),
        label: "New symbol",
        icon: Icon::NewSymbol,
        group: None,
        wheel: &[],
        key: None,
        search: &["symbol builder", "draw symbol", "library"],
        searchable: true,
        enabled: ok,
    },
    search_only(
        "symbol.update",
        "symbolupdate",
        Params::App(App::UpdateSymbol),
        "Update symbol",
        Icon::NewSymbol,
        &["update available", "newest version"],
    ),
    search_only(
        "symbol.updatestarters",
        "starterupdate",
        Params::App(App::UpdateStarters),
        "Update built-in symbols from library",
        Icon::NewSymbol,
        &["update from library", "out of date", "built-in symbols"],
    ),
    Action {
        id: "find.symbol",
        command: "symbols",
        params: Params::App(App::FindSymbol),
        label: "Find symbol",
        icon: Icon::Search,
        group: None,
        wheel: &[],
        key: None,
        search: &["library", "symbol search"],
        searchable: true,
        enabled: ok,
    },
    search_only(
        "component.convert",
        "convertcomponent",
        Params::Selected,
        "Symbol from drawing",
        Icon::Devices,
        &["drawn lines into a symbol", "make component", "device"],
    ),
];

/// Its commands that no action shows, each with the reason.
pub(crate) const PROGRAMMATIC_ONLY: &[(&str, &str)] = &[
    ("pointrole", "the Symbol panel's Connection points rows set it"),
    ("pointwires", "the Symbol panel's Connection points rows set it"),
    ("pointheading", "the Symbol panel's Connection points, Headings"),
    // Library ▸ Images lists, adds, renames, replaces and removes them.
    ("images", "a read; Library ▸ Images lists them"),
    ("addimage", "Library ▸ Images: Add image"),
    ("renameimage", "Library ▸ Images: the name cell"),
    ("replaceimage", "Library ▸ Images: Replace"),
    ("removeimage", "Library ▸ Images: Remove"),
    ("cleanupimages", "Library ▸ Images: Clean up"),
    // Library ▸ Libraries does what these do, by the same functions.
    ("libraryfiles", "a read; Library ▸ Libraries lists them"),
    ("libraryopen", "Library ▸ Libraries: Open file"),
    ("libraryoffer", "Library ▸ Libraries: Offered"),
    ("libraryremove", "Library ▸ Libraries: Remove"),
    ("librarystandard", "Settings ▸ Standard: the list of standards"),
    ("librarygroup", "Library ▸ Libraries ▸ In this project: a group's switch"),
    // The types a project uses, which no window edits yet.
    ("terminaltype", "a script or an agent edits a terminal type; the window has no editor of one yet"),
    // Library ▸ Parts and the Manufacturer Part No of Device properties.
    ("partfind", "a read; Library ▸ Parts lists them"),
    ("partshow", "a read; Library ▸ Parts shows the picked one in Properties"),
    ("partpick", "Device properties: Manufacturer Part No, and Library ▸ Parts: Take for a device"),
    // Library ▸ Title blocks reads and writes them (the list, the editor's Save, Import DXF).
    ("titleblocks", "a read; Library ▸ Title blocks lists them"),
    ("titleblock", "Library ▸ Title blocks: + Title block and the editor's Save"),
    ("titleblockimport", "Library ▸ Title blocks: Import DXF and the Logo tool"),
    // The builder's Save and the review drawer.
    ("symbolnew", "the builder's Save"),
    ("symboledit", "the builder's Save"),
    ("symboldelete", "a right-click in the Symbol library and Library ▸ Symbols: Delete"),
    ("symbolimpact", "the builder's review drawer"),
    ("symboldraws", "Drawn here, in the Symbol card of Properties"),
    ("makesymbol", "the builder's Save (Make symbol)"),
    // No wheel slot.
    ("contcaption", "the command line and the inspector's Caption row"),
];
