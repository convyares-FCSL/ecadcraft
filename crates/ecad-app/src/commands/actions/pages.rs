//! Actions of pages and folders.

use super::*;

/// The wheels of an empty page and of a page row.
pub(crate) const WHEEL: &[Action] = &[
    slot(
        "page.properties",
        "pageprops",
        Params::App(App::PageProperties),
        "Page properties",
        Icon::Properties,
        &[(K::EmptyPage, S::Bottom), (K::PageRow, S::Bottom), (K::Enclosure, S::Bottom)],
        ok,
    ),
    slot("page.row", "", Params::App(App::PageRow), "Show page in Pages", Icon::ShowRow, &[(K::EmptyPage, S::BottomRight)], ok),
    slot("page.linerow", "", Params::App(App::LineRow), "Row of this line", Icon::GoTo, &[(K::EmptyPage, S::Right)], ok),
    slot("page.print", "print", Params::App(App::Print), "Print…", Icon::WorkspaceRelease, &[(K::EmptyPage, S::TopLeft)], ok),
    slot(
        "page.new",
        "newpage",
        Params::App(App::NewPage),
        "New page",
        Icon::NewPage,
        &[(K::EmptyPage, S::TopRight), (K::PageRow, S::TopRight)],
        write,
    ),
    slot("page.open", "openpage", Params::App(App::OpenPage), "Open", Icon::GoTo, &[(K::PageRow, S::Right)], ok),
    slot("page.rename", "renamepage", Params::App(App::RenamePage), "Rename", Icon::Edit, &[(K::EmptyPage, S::Top), (K::PageRow, S::Top)], write),
    slot("page.duplicate", "duplicatepage", Params::App(App::DuplicatePage), "Duplicate", Icon::Duplicate, &[(K::PageRow, S::TopLeft)], write),
    slot("page.preview", "", Params::App(App::PreviewPage), "Preview", Icon::Eye, &[], ok),
    slot("page.folder", "newfolder", Params::App(App::NewFolder), "New folder", Icon::Pages, &[], write),
];

/// Its commands that no action shows, each with the reason.
pub(crate) const PROGRAMMATIC_ONLY: &[(&str, &str)] = &[
    ("modifyunderlay", "the Page card's Background section sets the scale"),
    ("deleteunderlay", "the Page card's Background section, Delete"),
    ("underlayinfo", "a read; the Page card's Background section shows it"),
    // The Book's folder row and header menu, and the Page tab's front pages.
    ("folderprops", "the Book: a folder row's Start number…"),
    ("renumberpages", "the Book: Renumber pages"),
    ("deletepage", "the Page tab's front page toggles, and the Book's Delete on generated pages"),
    ("movepage", "the Pages tab (drag)"),
    ("renamefolder", "the Pages tab"),
    ("movefolder", "the Pages tab"),
    ("deletefolder", "the Pages tab"),
];
