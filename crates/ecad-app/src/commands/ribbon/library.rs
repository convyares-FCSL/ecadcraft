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
    /// A tool of the title block editor.
    Tool(Tool),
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
            LibraryRun::NewBlock | LibraryRun::CopyToEdit => Command("titleblock"),
            LibraryRun::ImportDxf => Command("titleblockimport"),
            LibraryRun::Images(i) => i.reach(),
            LibraryRun::Libraries(l) => l.reach(),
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
pub(crate) const TABS: &[&[Group]] = &[LIBRARY, LIBRARY_PARTS, TITLE_BLOCKS, TITLE_BLOCK_BUILT_IN, IMAGES, LIBRARIES];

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
    g(
        "Modify",
        5,
        &[
            b("Move", Icon::Move, None, Run::Shell(ShellRun::Library(LibraryRun::Tool(Tool::Move)))),
            b("Copy", Icon::Duplicate, None, Run::Shell(ShellRun::Library(LibraryRun::Tool(Tool::Copy)))),
            b("Rotate", Icon::Rotate, Some("action.rotate"), Run::Shell(ShellRun::Library(LibraryRun::Tool(Tool::Rotate)))),
            b("Mirror X", Icon::Mirror, Some("action.mirror"), Run::Shell(ShellRun::Library(LibraryRun::Tool(Tool::MirrorX)))),
            more("Mirror Y", Icon::Mirror, Run::Shell(ShellRun::Library(LibraryRun::Tool(Tool::MirrorY)))),
            more("Mirror in a line", Icon::Mirror, Run::Shell(ShellRun::Library(LibraryRun::Tool(Tool::MirrorLine)))),
            next_early("Trim", Icon::Disconnect, Run::Shell(ShellRun::Library(LibraryRun::Tool(Tool::Trim)))),
            next_early("Extend", Icon::Line, Run::Shell(ShellRun::Library(LibraryRun::Tool(Tool::Extend)))),
            more("Align in a row", Icon::TerminalBlock, Run::Shell(ShellRun::Library(LibraryRun::Tool(Tool::AlignRow)))),
            more("Align in a column", Icon::TerminalBlockPin, Run::Shell(ShellRun::Library(LibraryRun::Tool(Tool::AlignColumn)))),
            more("Array", Icon::DeviceGrid, Run::Shell(ShellRun::Library(LibraryRun::Tool(Tool::Array)))),
            more("Match properties", Icon::Properties, Run::Shell(ShellRun::Library(LibraryRun::Tool(Tool::Match)))),
            more("Fillet", Icon::Arc, Run::Shell(ShellRun::Library(LibraryRun::Tool(Tool::Fillet)))),
            more("Chamfer", Icon::Polyline, Run::Shell(ShellRun::Library(LibraryRun::Tool(Tool::Chamfer)))),
        ],
        &[],
    ),
    g("Show", 2, &[SAMPLE, b("Snap", Icon::Snap, None, Run::Shell(ShellRun::Library(LibraryRun::Snap)))], &[]),
    g("Sheet", 1, &[b("Frame", Icon::NewPage, None, Run::Shell(ShellRun::Library(LibraryRun::Frame)))], &[]),
];
