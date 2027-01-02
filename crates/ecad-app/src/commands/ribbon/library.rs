//! Library's tabs: Libraries, Symbols, Parts, Title blocks and Images.

use super::*;
use crate::commands::reach::{self, Reach};
use crate::sketch::Tool;

/// What a Library ribbon button does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LibraryRun {
    /// Edit the picked symbol (a built-in one as a project copy).
    Edit,
    /// Save the picked symbol to a library.
    SaveToLibrary,
    /// Place the picked symbol on the page that was open.
    Place,
    /// Make a symbol of the lines picked on the page that was open, or picked there now.
    FromDrawing,
    /// A tool of the title block editor, or of the symbol builder while a symbol is open.
    Tool(Tool),
    /// What else is done to the symbol that is open.
    Builder(BuilderRun),
    /// Show sample values in the title block.
    Sample,
    /// Snap to the title block's millimetre grid.
    Snap,
    /// The title block's frame and zones.
    Frame,
    /// A new title block.
    NewBlock,
    /// A copy of the open built-in title block, to change.
    CopyToEdit,
    /// A title block from a DXF.
    ImportDxf,
    /// The project's images.
    Images(ImagesRun),
    /// The libraries of this computer.
    Libraries(LibrariesRun),
}

impl LibraryRun {
    /// What an agent runs to do the same.
    pub(crate) const fn reach(self) -> Reach {
        use Reach::{Command, Window};
        match self {
            LibraryRun::Edit => Command("symboledit"),
            LibraryRun::SaveToLibrary => Reach::Gap(NOT_YET),
            LibraryRun::Place => Command("place"),
            LibraryRun::FromDrawing => Command("convertcomponent"),
            LibraryRun::Tool(_) | LibraryRun::Sample | LibraryRun::Snap | LibraryRun::Frame => Window(reach::EDITOR),
            LibraryRun::Builder(b) => b.reach(),
            LibraryRun::NewBlock | LibraryRun::CopyToEdit => Command("titleblock"),
            LibraryRun::ImportDxf => Command("titleblockimport"),
            LibraryRun::Images(i) => i.reach(),
            LibraryRun::Libraries(l) => l.reach(),
        }
    }
}

/// What a button of the symbol builder does that is no tool.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BuilderRun {
    /// Into the project; of one that is there already, what it changes is shown first.
    Save,
    /// The edit of a saved symbol as a symbol of its own.
    SaveAsNew,
    /// Back to the browser. What was changed stays among the drafts.
    Close,
    /// How it works is worked by clicking contacts: nothing else can be picked there.
    Pick,
    /// Ready-drawn contacts.
    Contacts,
    /// A part of the drawing that is there many times.
    Repeat,
    /// One more position at the end, and the last one away.
    AddPosition,
    TakePosition,
}

impl BuilderRun {
    /// What an agent runs to do the same.
    pub(crate) const fn reach(self) -> Reach {
        use Reach::{Command, Window};
        match self {
            BuilderRun::Save => Command("symbolnew"),
            BuilderRun::SaveAsNew => Command("symboledit"),
            _ => Window(reach::EDITOR),
        }
    }

    /// The button's stable id.
    pub(crate) const fn id(self) -> Option<&'static str> {
        use crate::library::details;
        match self {
            BuilderRun::Save => Some(details::SAVE),
            BuilderRun::SaveAsNew => Some(details::SAVE_AS),
            BuilderRun::Close => Some(details::CLOSE),
            _ => None,
        }
    }
}

/// What a Library \u{25b8} Images ribbon button does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImagesRun {
    /// A picture into the project.
    Add,
    /// Another picture for the picked image.
    Replace,
    /// The picked image out of the project.
    Remove,
    /// The picked image onto a page: it follows the pointer.
    Place,
    /// The first page or device that uses the picked image.
    GoTo,
    /// Pictures nothing needs any more out of the file.
    CleanUp,
}

impl ImagesRun {
    /// What an agent runs to do the same.
    pub(crate) const fn reach(self) -> Reach {
        use Reach::{Command, Window};
        match self {
            ImagesRun::Add => Command("addimage"),
            ImagesRun::Replace => Command("replaceimage"),
            ImagesRun::Remove => Command("removeimage"),
            ImagesRun::Place => Command("placeimage"),
            ImagesRun::GoTo => Window(reach::GO_TO),
            ImagesRun::CleanUp => Command("cleanupimages"),
        }
    }
}

/// What is missing where a button is greyed for everybody.
const NOT_YET: &str = "the window can't do it yet either";

/// What a Library \u{25b8} Libraries ribbon button does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LibrariesRun {
    /// A library file onto the list.
    Open,
    /// A new library that stands on the picked one.
    NewFrom,
    /// The picked library as one file, or as its source folder.
    SendOut,
    /// The picked library off the list.
    Remove,
    /// What is new in the picked library, beside what the project has.
    Update,
}

impl LibrariesRun {
    /// What an agent runs to do the same.
    pub(crate) const fn reach(self) -> Reach {
        use Reach::{Command, Gap};
        match self {
            LibrariesRun::Open => Command("libraryopen"),
            LibrariesRun::Remove => Command("libraryremove"),
            LibrariesRun::NewFrom | LibrariesRun::SendOut | LibrariesRun::Update => Gap(NOT_YET),
        }
    }
}

/// The groups of `tab`.
pub(super) fn groups(tab: Tab) -> &'static [Group] {
    match tab {
        Tab::Parts => LIBRARY_PARTS,
        Tab::TitleBlocks => TITLE_BLOCKS,
        Tab::Images => IMAGES,
        Tab::Libraries => LIBRARIES,
        _ => LIBRARY,
    }
}

/// Every tab's groups.
pub(crate) const TABS: &[&[Group]] =
    &[LIBRARY, SYMBOL_SIDE, WORKS_SIDE, PANEL_SIDE, LIBRARY_PARTS, TITLE_BLOCKS, TITLE_BLOCK_BUILT_IN, IMAGES, LIBRARIES];

/// Library \u{25b8} Symbols.
const LIBRARY: &[Group] = &[
    g(
        "New",
        3,
        &[
            b("Symbol", Icon::NewSymbol, None, Run::Action("symbol.new")),
            b("Symbol from drawing", Icon::Pencil, None, Run::Shell(ShellRun::Library(LibraryRun::FromDrawing))),
        ],
        &[],
    ),
    g(
        "Symbol",
        2,
        &[
            b("Edit", Icon::Edit, None, Run::Shell(ShellRun::Library(LibraryRun::Edit))),
            b("Place", Icon::Pin, None, Run::Shell(ShellRun::Library(LibraryRun::Place))),
            b("Save to library", Icon::Book, None, Run::Shell(ShellRun::Library(LibraryRun::SaveToLibrary))),
        ],
        &[],
    ),
    g("Find", 1, &[b("Find symbol", Icon::Search, None, Run::Action("find.symbol"))], &[]),
];

const fn libraries(run: LibrariesRun) -> Run {
    Run::Shell(ShellRun::Library(LibraryRun::Libraries(run)))
}

/// Library \u{25b8} Libraries: the libraries of this computer.
const LIBRARIES: &[Group] = &[
    g(
        "New",
        3,
        &[b("Open file", Icon::Folder, None, libraries(LibrariesRun::Open)), b("New from this", Icon::Plus, None, libraries(LibrariesRun::NewFrom))],
        &[],
    ),
    g(
        "Library",
        2,
        &[b("Send out", Icon::GoTo, None, libraries(LibrariesRun::SendOut)), b("Remove", Icon::Delete, None, libraries(LibrariesRun::Remove))],
        &[],
    ),
    g("Update", 4, &[b("Look at update", Icon::Eye, None, libraries(LibrariesRun::Update))], &[]),
];

/// Library \u{25b8} Parts: the parts the project uses, to read; nothing to press.
const LIBRARY_PARTS: &[Group] = &[];

const fn images(run: ImagesRun) -> Run {
    Run::Shell(ShellRun::Library(LibraryRun::Images(run)))
}

/// Library \u{25b8} Images: the pictures the project keeps.
const IMAGES: &[Group] = &[
    g("New", 3, &[b("Add image", Icon::Plus, None, images(ImagesRun::Add))], &[]),
    g(
        "Image",
        2,
        &[
            b("Place", Icon::Pin, None, images(ImagesRun::Place)),
            b("Go to", Icon::GoTo, None, images(ImagesRun::GoTo)),
            b("Replace", Icon::Folder, None, images(ImagesRun::Replace)),
            b("Remove", Icon::Delete, None, images(ImagesRun::Remove)),
        ],
        &[],
    ),
    g("File", 1, &[b("Clean up", Icon::Checks, None, images(ImagesRun::CleanUp))], &[]),
];

const NEW_BLOCK: Group = g(
    "New",
    4,
    &[
        b("Title block", Icon::Plus, None, Run::Shell(ShellRun::Library(LibraryRun::NewBlock))),
        b("Import DXF", Icon::Folder, None, Run::Shell(ShellRun::Library(LibraryRun::ImportDxf))),
    ],
    &[],
);
const SAMPLE: Button = b("Sample values", Icon::Eye, None, Run::Shell(ShellRun::Library(LibraryRun::Sample)));

/// Library \u{25b8} Title blocks with a built-in one open: it stays as it is, so in place of the tools is a copy to change.
pub const TITLE_BLOCK_BUILT_IN: &[Group] = &[
    NEW_BLOCK,
    g("Edit", 3, &[b("Copy to edit", Icon::Duplicate, None, Run::Shell(ShellRun::Library(LibraryRun::CopyToEdit)))], &[]),
    g("Show", 2, &[SAMPLE], &[]),
];

const fn tool(tool: Tool) -> Run {
    Run::Shell(ShellRun::Library(LibraryRun::Tool(tool)))
}

const fn builder(run: BuilderRun) -> Run {
    Run::Shell(ShellRun::Library(LibraryRun::Builder(run)))
}

/// Modify, the same over a symbol and a title block; `key`: what starts Move.
const fn modify(key: Option<&'static str>) -> [Button; 14] {
    [
        b("Move", Icon::Move, key, tool(Tool::Move)),
        b("Copy", Icon::Duplicate, None, tool(Tool::Copy)),
        b("Rotate", Icon::Rotate, Some("action.rotate"), tool(Tool::Rotate)),
        b("Mirror X", Icon::Mirror, Some("action.mirror"), tool(Tool::MirrorX)),
        more("Mirror Y", Icon::Mirror, tool(Tool::MirrorY)),
        more("Mirror in a line", Icon::Mirror, tool(Tool::MirrorLine)),
        next_early("Trim", Icon::Disconnect, tool(Tool::Trim)),
        next_early("Extend", Icon::Line, tool(Tool::Extend)),
        more("Align in a row", Icon::TerminalBlock, tool(Tool::AlignRow)),
        more("Align in a column", Icon::TerminalBlockPin, tool(Tool::AlignColumn)),
        more("Array", Icon::DeviceGrid, tool(Tool::Array)),
        more("Match properties", Icon::Properties, tool(Tool::Match)),
        more("Fillet", Icon::Arc, tool(Tool::Fillet)),
        more("Chamfer", Icon::Polyline, tool(Tool::Chamfer)),
    ]
}
const SYMBOL_MODIFY: [Button; 14] = modify(Some("builder.modify"));
const BLOCK_MODIFY: [Button; 14] = modify(None);

/// The symbol that is open: always whole, so Save is in reach at any width.
const OPEN_SYMBOL: Group = g(
    "Symbol",
    STAYS,
    &[
        b("Save to project", Icon::Save, None, builder(BuilderRun::Save)),
        b("Save as new", Icon::Duplicate, None, builder(BuilderRun::SaveAsNew)),
        b("Close", Icon::Close, None, builder(BuilderRun::Close)),
    ],
    &[],
);

/// Library \u{25b8} Symbols while a symbol is open, on its Symbol side.
pub const SYMBOL_SIDE: &[Group] = &[
    OPEN_SYMBOL,
    g(
        "Draw",
        3,
        &[
            b("Select", Icon::Select, Some("builder.select"), tool(Tool::Select)),
            b("Line", Icon::Line, Some("builder.draw"), tool(Tool::Line)),
            early("Polyline", Icon::Polyline, tool(Tool::Polyline)),
            b("Rectangle", Icon::Rectangle, None, tool(Tool::Rectangle)),
            early("Circle", Icon::Circle, tool(Tool::Circle)),
            early("Arc", Icon::Arc, tool(Tool::Arc)),
            b("Text", Icon::Text, Some("builder.text"), tool(Tool::Text)),
        ],
        &[],
    ),
    g(
        "inspector.points.add_heading",
        4,
        &[
            b("library.builder.point", Icon::ConnectionPoint, Some("builder.point"), tool(Tool::Point)),
            b("inspector.layout_tab.slot", Icon::TextSlot, Some("builder.slot"), tool(Tool::Slot)),
            b("library.builder.origin", Icon::Origin, Some("builder.origin"), tool(Tool::Origin)),
            next_early("library.browser.contacts", Icon::Connect, builder(BuilderRun::Contacts)),
            next_early("library.smart.repeat", Icon::DeviceGrid, builder(BuilderRun::Repeat)),
        ],
        &[],
    ),
    g("Modify", 2, &SYMBOL_MODIFY, &[]),
];

/// The same on How it works: contacts are clicked, and a position is added or taken away.
pub const WORKS_SIDE: &[Group] = &[
    OPEN_SYMBOL,
    g("library.ribbon.pick", 2, &[b("Select", Icon::Select, Some("builder.select"), builder(BuilderRun::Pick))], &[]),
    g(
        "simulation.field.positions",
        3,
        &[
            b("inspector.layout_tab.position", Icon::Plus, None, builder(BuilderRun::AddPosition)),
            b("library.ribbon.remove_the_last", Icon::Minus, None, builder(BuilderRun::TakePosition)),
        ],
        &[],
    ),
];

/// The same on Panel, whose front is set in the panel at the right.
pub const PANEL_SIDE: &[Group] = &[OPEN_SYMBOL];

/// Library \u{25b8} Title blocks: the editor's tools.
const TITLE_BLOCKS: &[Group] = &[
    NEW_BLOCK,
    g(
        "Draw",
        3,
        &[
            b("Select", Icon::Select, Some("titleblock.select"), Run::Shell(ShellRun::Library(LibraryRun::Tool(Tool::Select)))),
            b("Line", Icon::Line, Some("titleblock.line"), Run::Shell(ShellRun::Library(LibraryRun::Tool(Tool::Line)))),
            early("Polyline", Icon::Polyline, Run::Shell(ShellRun::Library(LibraryRun::Tool(Tool::Polyline)))),
            b("Rectangle", Icon::Rectangle, None, Run::Shell(ShellRun::Library(LibraryRun::Tool(Tool::Rectangle)))),
            early("Circle", Icon::Circle, Run::Shell(ShellRun::Library(LibraryRun::Tool(Tool::Circle)))),
            early("Arc", Icon::Arc, Run::Shell(ShellRun::Library(LibraryRun::Tool(Tool::Arc)))),
            b("Text", Icon::Text, Some("titleblock.text"), Run::Shell(ShellRun::Library(LibraryRun::Tool(Tool::Text)))),
            b("Field", Icon::Table, Some("titleblock.field"), Run::Shell(ShellRun::Library(LibraryRun::Tool(Tool::Field)))),
            b("Logo", Icon::Folder, Some("titleblock.logo"), Run::Shell(ShellRun::Library(LibraryRun::Tool(Tool::Logo)))),
        ],
        &[],
    ),
    g("Modify", 5, &BLOCK_MODIFY, &[]),
    g("Show", 2, &[SAMPLE, b("Snap", Icon::Snap, None, Run::Shell(ShellRun::Library(LibraryRun::Snap)))], &[]),
    g("Sheet", 1, &[b("Frame", Icon::NewPage, None, Run::Shell(ShellRun::Library(LibraryRun::Frame)))], &[]),
];
