//! The **Project** panel, on the far left, in four tabs: Pages (the project's pages in page order,
//! in their folders; one click makes a page the active page, and the page and folder actions go
//! through the page commands; only generated pages and drawing from 3D pages can be deleted), Devices, Checks and History.
//! Its header also holds the project's status, file actions and the folder note.
//!
//! The panel only reads: it keeps a copy of the rows ([`ecad_engine::PageRow`]) and rebuilds it
//! when the project's change count moves (one integer compared per frame; a rebuild reads
//! `page_order` and page titles only). The list is virtualised, so a frame draws only the visible
//! rows whatever the page count. Everything it does is returned as [`Action`]s for the app to
//! run through the command path.
//!
//! Excluded: lists of cables or references (their own panels).

use ecad_text_macros::tr;
use ecad_widgets::control::InPlace as InPlaceField;
use ecad_widgets::table::Selection;
use ecad_widgets::tokens::Icon;
use std::collections::BTreeSet;

use ecad_engine::{PageRow, TreeRow};
use ecad_model::{FolderId, PageId};
use eframe::egui::{self, Color32, Key, Modifiers, Rect, RichText, Sense, Stroke, pos2, vec2};

/// A folder's fold chevron, the folder and check marks, and a folder's add button.
const CHEVRON: f32 = 10.0;
const MARK: f32 = 14.0;
const ADD_BUTTON: f32 = 20.0;
/// The side of a button of the view switch.
const VIEW_BUTTON: f32 = 26.0;
/// A page's thumbnail in the list.
const THUMB: egui::Vec2 = egui::vec2(38.0, 26.0);

/// Row height.
pub const ROW_H: f32 = 20.0;
/// Book's row height: with thumbnails, and as a plain list.
pub(crate) const THUMB_ROW_H: f32 = 36.0;
pub(crate) const LIST_ROW_H: f32 = 26.0;
/// The search field, and the items of a page row's menu for the pages picked.
pub const FIND: &str = "Find a page";
pub const MOVE_TO_FOLDER: &str = "Move to folder";
pub const DUPLICATE: &str = "Duplicate";
pub const DELETE_PAGES: &str = "Delete…";
/// The view switch beside the search.
pub const VIEW_LIST: &str = "Show the pages as a list";
pub const VIEW_THUMBS: &str = "Show the pages with thumbnails";
/// A folder row's menu items.
pub(crate) const START_NUMBER: &str = "Start number…";
pub(crate) const RENUMBER_PAGES: &str = "Renumber pages";
/// A page number as Book shows it: a plain number padded to two digits (`2` → `02`).
pub fn padded(number: &str) -> String {
    if number.len() < 2 && ecad_model::naming::words::is_digits(number) { format!("{number:0>2}") } else { number.to_string() }
}
/// `text` cut with `…` to `width` in `font` (the panels' rows).
pub(crate) fn cut_text(ui: &egui::Ui, text: &str, font: &egui::FontId, width: f32) -> String {
    cut(ui, text, font, width)
}
/// The accessible label of a group row's +: `New page in Power`.
pub fn add_in_label(name: &str) -> String {
    tr!("pages.project_panel.new_page_in_name", name = name.to_string())
}
/// Accessible labels of the header buttons (named `ecad.project.*`).
pub const NEW_PAGE: &str = "New page";
pub const COLLAPSE: &str = "Collapse the Project panel";
/// Accessible label of the rename field.
pub const RENAME: &str = "Page title";
/// A folder's start number while it has none; typed, it takes the number away as an empty field does.
pub const NO_START: &str = "\u{2013}";
/// Said where writing is disabled.
pub const READ_ONLY: &str = "The project is read-only.";

/// The least height a card's list of `n` rows of `row_h` needs with a foot of `foot_h` under it: a row, the page bar when
/// the rows do not all fit, and the foot.
pub(crate) fn least_list(ui: &egui::Ui, n: usize, row_h: f32, foot_h: f32) -> f32 {
    let whole = n as f32 * row_h + foot_h;
    let paged = ecad_widgets::paging::LongLists::shown(ui.ctx()) == ecad_widgets::paging::LongLists::Pages && whole > ui.available_height();
    row_h + foot_h + if paged { ecad_widgets::tokens::size::ROW_TABLE } else { 0.0 }
}

/// Said when the active page itself is asked for a preview.
pub(crate) const ALREADY_SHOWN: &str = "This page is already shown.";
/// Accessible labels of the header's folder buttons.
pub const NEW_FOLDER: &str = "New folder";
/// The folder menu's entry for a folder inside a folder.
pub(crate) const NEW_SUB_FOLDER: &str = "New sub-folder";
/// Accessible label of the page-number field.
pub const NUMBER: &str = "Page number";
/// Accessible label of the folder-name field.
pub const FOLDER_NAME: &str = "Folder name";
/// Accessible label of Back to current.
pub const BACK_TO_CURRENT: &str = "Back to current";
/// Indent per folder level, in points.
pub(crate) const INDENT: f32 = 12.0;

/// The accessible label of a folder row: `Folder Schematic layouts: 3 pages`.
pub(crate) fn folder_label(name: &str, pages: usize) -> String {
    tr!("pages.project_panel.folder_name_pages", name = name.to_string(), pages = tr!("library.review.n_page", n = pages as u64))
}

/// The accessible label of row `number` with `title`: `Page 2: Field`.
pub fn row_label(number: &str, title: &str) -> String {
    tr!("pages.project_panel.page_number_title", number = number.to_string(), title = title.to_string())
}

/// What the user asked the panel for.
#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    /// Make this page the active page (`openpage`).
    Open(PageId),
    /// Show this sheet (0-based) of a report page of several sheets (`openpage` with a sheet).
    OpenSheet(PageId, usize),
    /// `newpage` titled with its number, then rename it in place.
    New,
    /// `renamepage` with this title (trimmed by the command).
    Rename(PageId, String),
    /// `movepage` to this 1-based place.
    Move(PageId, usize),
    /// Open (or close, when it is shown) the preview of this page.
    Preview(PageId),
    /// Header file actions.
    NewProject,
    OpenProject,
    SaveAs,
    /// Make a project of one's own from the sample open to look at.
    UseSample,
    CloseProject,
    /// Devices tab: show the first symbol's page and select every one of these symbols on it (a
    /// device's symbols, in the list's order).
    GotoSymbols(Vec<ecad_model::RepresentationId>),
    /// The same, and leave a list that has no page beside it for the workspace the page is shown in.
    OpenSymbols(Vec<ecad_model::RepresentationId>),
    /// Devices tab: start placing what this device has still to draw; `dragged`, the pointer is down and lets go where
    /// it goes.
    PlaceDevice {
        device: ecad_model::DeviceId,
        dragged: bool,
    },
    /// Devices tab on a panel layout page: start placing this device's footprint.
    PlaceFootprint(ecad_model::DeviceId),
    /// Devices tab: `setprop` of a device property (`merge` takes another
    /// device's tag by making this device part of it).
    SetDeviceProperty {
        component: ecad_model::DeviceId,
        key: &'static str,
        value: String,
        /// How a taken tag is resolved (`swap`, `merge`, `next`).
        conflict: Option<&'static str>,
    },
    /// Rename this page in the name box (the row's right-click menu).
    RenameInBox(PageId),
    /// Show this page and its properties (the row's right-click menu).
    PageProperties(PageId),
    /// `folderprops {folder, start}` (`None` clears).
    SetFolderStart(FolderId, Option<String>),
    /// `renumberpages {folder?}`, asked about first.
    RenumberPages(Option<FolderId>),
    /// `duplicatepage {page}`.
    DuplicatePage(PageId),
    /// `deletepage {pages}` (the pages Delete takes), asked about first; pages of one enclosure's layout ask about the enclosure instead.
    DeletePages(Vec<PageId>),
    /// Ask whether to delete this enclosure with its layout.
    AskDeleteEnclosure(ecad_model::EnclosureId),
    /// A Checks fix's command line (a page type or folder start fix).
    RunLine(String),
    /// Checks tab: show this row's page, centre on it, select it, ring it.
    GotoCheck(Box<ecad_electrical::checks::Check>),
    /// The same, and leave a list that has no page beside it for the workspace the page is shown in.
    OpenCheck(Box<ecad_electrical::checks::Check>),
    /// Checks tab: open Help at what this check means.
    HelpOn(ecad_electrical::checks::Kind),
    /// Checks tab: `joinwires {at}` on this page.
    JoinWires(PageId, ecad_model::Pt),
    /// Checks tab: `renumberwires {scope: "unnumbered"}`.
    NumberThem,
    /// Checks tab: open Finalise numbering (the Renumber dialog, provisional scope).
    Finalise,
    /// Checks tab: show this row (a table over the title block), then start Move
    /// Mirror Table.
    MoveTable(Box<ecad_electrical::checks::Check>),
    /// Checks tab: open this page's number field in the Pages list.
    RenumberPage(PageId),
    /// Devices tab: open the Renumber dialog.
    Renumber,
    /// `movepage {pages, folder, index}`, one step (index 1 = first of that folder's pages that stay; `None`
    /// the end).
    MoveInto {
        pages: Vec<PageId>,
        folder: Option<FolderId>,
        index: Option<usize>,
    },
    /// `movefolder {folder, parent}`.
    MoveFolder {
        folder: FolderId,
        parent: Option<FolderId>,
    },
    /// `newfolder {name: "New folder", parent}`, then rename it in place.
    NewFolder(Option<FolderId>),
    /// `renamefolder`.
    RenameFolder(FolderId, String),
    /// `deletefolder`.
    DeleteFolder(FolderId),
    /// Open Renumber with this folder chosen.
    RenumberFolder(FolderId),
    /// New page in this folder (the name box, then `newpage {title, folder}`).
    NewPageIn(Option<FolderId>),
    /// `pageprops {page, number}`.
    SetNumber(PageId, String),
    /// Leave the revision view.
    BackToCurrent,
    /// Preview this page of the revision opened read-only.
    RevisionPage(PageId),
    /// Something the History tab asked for.
    History(crate::history::panel::Do),
    /// Checks' **Use it**: the one context a device's symbols share (`setlocation`).
    UseContext(ecad_model::DeviceId, ecad_electrical::locations::designations::Aspect),
    /// Checks' **Set location** / **Set function**: select the device's symbol, so the
    /// inspector shows its row.
    GoToDevice(ecad_model::DeviceId),
    /// Checks' **Type its part…**: select the device's symbol with its Parts (BOM) section open.
    ChoosePart(ecad_model::DeviceId),
    /// Checks' **Show in Settings**: Settings ▸ Project info.
    ShowDesignations,
    /// Checks' **Show**: Reports, BOM, Only ?.
    ShowReports,
    /// Checks' or the Symbol library's **Update from library**: `starterupdate`.
    UpdateStarters,
    /// Open the Reports window.
    Reports,
    /// Open Print Book, scoped to this folder when given.
    PrintBook(Option<FolderId>),
    /// The Release dialog for the pending revision.
    Release,
    /// `newpage {generated}`.
    NewGenerated(ecad_model::GenKind),
    /// `newpage {generated: "terminals", style: "graphic"}`.
    NewStripPage,
    /// The new page picker on Panel layout's list of locations (a panel layout page is made for a location).
    NewPanelLayout,
    /// Terminal strip Checks fixes: **Offer n**, **Renumber -X01**, **Set cores…**, **Next free core**,
    /// **Show** (Reports ▸ Cables, Only ?).
    OfferDrawn(ecad_model::DeviceId),
    RenumberStrip(ecad_model::DeviceId),
    SetCores(ecad_model::CableId),
    NextFreeCore(ecad_model::WireId),
    ShowCables,
    /// **Go to** Settings ▸ Standards at a style catalogue (`text`, `wire`…).
    OpenStandards(ecad_model::StyleCatalogue),
    /// A rating row's fix (Show rating, Use a size, Use Datasheet, Clear Protected by,
    /// Choose a table, Show the rated wires).
    RatingFix(ecad_electrical::checks::Fix),
    /// An open core's button `0` (Mark spare) or `1` (Go to the open end).
    CoreFix(ecad_electrical::checks::Fix, usize),
    /// A cable manager row's button `k` (Assign in the drawing… / Remove, Use the drawing /
    /// Go to, Set gland, Show).
    CableFix(ecad_electrical::checks::Fix, usize),
    /// **Edit block** (Library ▸ Title blocks on the page's frame, item selected) and
    /// **Clear the page's sheet** (`pageprops {page, sheet: null}`).
    EditTitleBlock(PageId, u16),
    ClearPageSheet(PageId),
    /// Terminal strip Checks fixes: the fix's button `0` or `1` (Split jumper bar / Remove partition, Drop missing
    /// positions / Delete jumper bar).
    AccessoryFix(ecad_electrical::checks::Fix, usize),
    /// The PLC variable cell of this slot's channel (its 0-based index), open for typing.
    EditPlcVariable(ecad_model::DeviceId, u32),
    /// Place ▸ Connector on this connector's lacking side, pin by pin.
    PlaceMates(ecad_model::DeviceId, ecad_electrical::symbols::Side),
    /// The Devices panel's Project →, Project ▸ Device list.
    ProjectDevices,
    /// **Show in Power**: Project ▸ Power ▸ Current with this device's source row selected.
    ShowPower(ecad_model::DeviceId),
    /// **Show in Heat** / **Choose heat transfer**: Project ▸ Power ▸ Heat with this enclosure selected.
    ShowHeat(ecad_model::EnclosureId),
    /// **Update from 3D**: take the drawing 3D last sent of this enclosure, or answer its questions.
    UpdateFrom3d(ecad_model::EnclosureId),
    /// Detach this enclosure from 3D, or let it follow 3D again.
    LinkTo3d(ecad_model::EnclosureId, ecad_model::objects::panel::in_3d::LinkTo3d),
    /// The warning level and the diversity groups: Settings ▸ Panel, power and ratings.
    OpenPowerSettings,
    /// **Open potentials**: Wiring ▸ Potentials.
    OpenPotentials,
}

/// A field typed in place over a row: a page number or a folder name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InPlace<T> {
    pub of: T,
    pub text: String,
    pub error: Option<String>,
    old: String,
}

/// One row of the Pages list as drawn: a folder, a page (index into the page rows), one sheet
/// (0-based) of the active page when it has several, or the `(empty)` line of an open folder
/// with nothing in it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Vis {
    Folder(usize),
    Page(usize),
    Sheet(usize, usize),
    Empty(FolderId, usize),
}

/// The sheets of the active page when it is a report page of several: the page, the sheet shown
/// (0-based) and every sheet's number.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Sheets {
    pub page: Option<PageId>,
    pub shown: usize,
    pub numbers: Vec<String>,
}

/// The panel's two tabs.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Pages,
    Devices,
    /// The Checks tab.
    Checks,
    /// The History tab.
    History,
}

/// Accessible labels of the tabs.
pub const PAGES_TAB: &str = "Pages";
pub const DEVICES_TAB: &str = "Devices";

/// A rename in place.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rename {
    pub page: PageId,
    pub text: String,
    /// The command's refusal, shown under the field.
    pub error: Option<String>,
    /// The title the field opened with (selected when it opens).
    old: String,
}

/// A row being dragged.
#[derive(Debug, Clone, PartialEq)]
struct Drag {
    /// The page taken hold of, and every page that goes with it, in book order.
    page: PageId,
    pages: Vec<PageId>,
    /// The gap the row would land in (0 = before the first row), while over the list.
    gap: Option<usize>,
    /// A folder is being dragged instead of a page.
    folder: Option<FolderId>,
    /// The folder row the pointer is over (drop into it).
    onto: Option<FolderId>,
}

/// What the header shows about the project, read by the app each frame.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Header {
    /// `None`: no project is open.
    pub name: Option<String>,
    /// The banner's old status line.
    pub status: String,
    /// Read-only and unconfirmed-save warnings.
    pub warnings: Vec<String>,
    pub read_only: bool,
    /// It is a sample, open to look at only: a project of one's own can be made from it.
    pub sample: bool,
    /// The folder note ([`crate::shell::app::NOTE`]), as one small line.
    pub note: &'static str,
    /// Snapshots can be exported (`--snapshots`).
    pub snapshots: bool,
    /// The branch shown, once the project has more than one branch.
    pub branch: Option<String>,
    /// The branch bar's text, on a branch other than `main` (`Branch "Option B" · from Rev A`).
    pub branch_bar: Option<String>,
    /// The parent's name, for Merge into… and Update from….
    pub parent: Option<String>,
    /// The pending rev, and the kept Checks' errors and warnings (`None` until the
    /// Checks are kept: the badge never builds them).
    pub release: Option<(String, Option<(usize, usize)>)>,
}

/// The panel's state.
#[derive(Debug, Default)]
pub struct ProjectPanel {
    /// Pages or Devices.
    pub tab: Tab,
    /// The Devices tab.
    pub devices: crate::devices::panel::DevicesPanel,
    /// The Checks tab.
    pub checks: crate::checks::panel::ChecksPanel,
    /// The History tab.
    pub history: crate::history::panel::HistoryPanel,
    /// The copy of the project's pages.
    rows: Vec<PageRow>,
    /// The project change count the copy was taken at, and which project (its pointer value).
    seen: Option<(u64, u64)>,
    /// The active page, read each frame.
    pub active: Option<PageId>,
    /// The page previewed now, for its row's icon.
    pub previewed: Option<PageId>,
    /// The keyboard cursor (a row index).
    pub cursor: Option<usize>,
    /// After a click in the panel, it takes Up/Down/Enter/F2/Space/Alt+arrows/Esc.
    pub armed: bool,
    /// The height the footer's buttons took last frame: more than one line when their words are long
    /// (a longer language), so the rows above leave room for every button.
    footer_need: f32,
    pub rename: Option<Rename>,
    drag: Option<Drag>,
    /// Scroll the row with this index into view on the next frame.
    reveal: Option<usize>,
    /// How many times the copy was rebuilt (tests: only when the project changed).
    pub rebuilds: u64,
    /// How many rows the last frame laid out (tests: the list is virtualised).
    pub rows_drawn: usize,
    /// A message under the header for one action (for example "Click a page first.").
    pub note: Option<String>,
    /// The Pages tree (folders and pages in book order).
    tree: Vec<TreeRow>,
    /// Pages changed by a commit while another page was shown: their rows show a dot until the
    /// page is shown. Kept by the shell from the change feed.
    pub changed: BTreeSet<PageId>,
    /// Folders folded in this session.
    pub folded: BTreeSet<FolderId>,
    /// The rows drawn now (folds applied), rebuilt only after a change or a fold.
    visible: Vec<Vis>,
    /// A page number or folder name being typed in place.
    pub number_edit: Option<InPlace<PageId>>,
    pub folder_rename: Option<InPlace<FolderId>>,
    /// The revision opened read-only: the bar's text.
    pub revision: Option<String>,
    /// Whether the tree has a folder (worked out on each new tree, not per row).
    folders_present: bool,
    /// Book shows thumbnails (else a plain list), set by the shell.
    pub thumbnails: bool,
    /// The pages picked, as in any list: what a drag and a row's menu act on. The open page need not be one.
    pub picked: Selection<PageId>,
    /// The page last seen open: a pick of one page goes with it.
    followed: Option<PageId>,
    /// The search text; while set, only the pages it finds are shown, without their folders.
    pub find: String,
    /// Each folder's start number, and the enclosure of each panel layout page, which Delete takes with it;
    /// read again when the project's change count moves.
    pub starts: std::collections::BTreeMap<FolderId, String>,
    pub layouts: std::collections::BTreeMap<PageId, ecad_model::EnclosureId>,
    pub starts_at: Option<u64>,
    /// The active page's sheets, listed under its row; read again when the change count, the page
    /// list or the active page moves (that key).
    sheets: Sheets,
    pub sheets_at: Option<(u64, u64, Option<PageId>, usize, Option<u64>)>,
    /// Every report page of several sheets and its sheets' numbers: each sheet is a page of the Book, its row after
    /// the report's own (the first sheet).
    reports: std::collections::BTreeMap<PageId, Vec<String>>,
    /// A folder's start number being typed in place.
    pub start_edit: Option<InPlace<FolderId>>,
}

impl ProjectPanel {
    /// The height of Book's rows (thumbnails or list).
    pub fn row_h(&self) -> f32 {
        if self.thumbnails { THUMB_ROW_H } else { LIST_ROW_H }
    }

    /// The rows of the copy.
    pub fn rows(&self) -> &[PageRow] {
        &self.rows
    }

    /// Bring the copy up to date: `count` is the project's page list version
    /// (`Project::page_list_version`), `project` names the project, `rows` reads the rows (called
    /// only when either differs from the copy's).
    pub fn sync(&mut self, project: u64, count: u64, rows: impl FnOnce() -> Option<Vec<TreeRow>>) {
        if self.seen == Some((project, count)) {
            return;
        }
        if let Some(r) = rows() {
            self.set_tree(r);
            self.seen = Some((project, count));
            self.rebuilds += 1;
            if let Some(c) = self.cursor
                && c >= self.rows.len()
            {
                self.cursor = self.rows.len().checked_sub(1);
            }
            if self.rename.as_ref().is_some_and(|r| !self.rows.iter().any(|x| x.id == r.page)) {
                self.rename = None;
            }
        }
    }

    /// The active page's sheets: which is shown and every sheet's number.
    #[must_use]
    pub fn sheets(&self) -> &Sheets {
        &self.sheets
    }

    /// Take the active page's sheets (listed under its row when it has more than one).
    pub fn set_sheets(&mut self, sheets: Sheets) {
        if self.sheets != sheets {
            self.sheets = sheets;
            self.relayout();
        }
    }

    /// Take every report page of several sheets and its sheets' numbers.
    pub fn set_reports(&mut self, reports: std::collections::BTreeMap<PageId, Vec<String>>) {
        if self.reports != reports {
            self.reports = reports;
            // The pages of the book changed: what reads the rows (Publish) works them out again.
            self.rebuilds += 1;
            self.relayout();
        }
    }

    /// The sheets' numbers of `page` when it is a report of several sheets.
    #[must_use]
    pub fn report_sheets(&self, page: PageId) -> Option<&[String]> {
        self.reports.get(&page).map(Vec::as_slice)
    }

    /// Take a new tree: the page rows and the drawn rows follow.
    pub fn set_tree(&mut self, tree: Vec<TreeRow>) {
        self.rows = tree
            .iter()
            .filter_map(|r| match r {
                TreeRow::Page(p) => Some(p.clone()),
                TreeRow::Folder { .. } => None,
            })
            .collect();
        self.tree = tree;
        // Pages no longer in the book are not picked.
        let there: BTreeSet<PageId> = self.rows.iter().map(|r| r.id).collect();
        self.picked.retain(|p| there.contains(&p));
        self.relayout();
    }

    /// The tree as copied.
    pub fn tree(&self) -> &[TreeRow] {
        &self.tree
    }

    /// Fold or unfold `folder` (nothing recorded).
    pub fn toggle_fold(&mut self, folder: FolderId) {
        if !self.folded.remove(&folder) {
            self.folded.insert(folder);
        }
        self.relayout();
    }

    /// The rows to draw: folded folders hide what is inside them; an open empty folder shows
    /// `(empty)`. O(tree rows).
    fn relayout(&mut self) {
        self.folders_present = self.tree.iter().any(|r| matches!(r, TreeRow::Folder { .. }));
        let find = self.find.trim().to_lowercase();
        if !find.is_empty() {
            self.visible = self
                .rows
                .iter()
                .enumerate()
                .filter(|(_, r)| r.title.to_lowercase().contains(&find) || r.number.to_lowercase().contains(&find))
                .map(|(i, _)| Vis::Page(i))
                .collect();
            return;
        }
        let mut out = Vec::with_capacity(self.tree.len());
        let mut hide_below: Option<usize> = None;
        let mut page_i = 0usize;
        for (i, r) in self.tree.iter().enumerate() {
            let depth = match r {
                TreeRow::Folder { depth, .. } => *depth,
                TreeRow::Page(p) => p.depth + 1,
            };
            if hide_below.is_some_and(|d| depth > d) {
                if matches!(r, TreeRow::Page(_)) {
                    page_i += 1;
                }
                continue;
            }
            hide_below = None;
            match r {
                TreeRow::Folder { id, depth, .. } => {
                    out.push(Vis::Folder(i));
                    if self.folded.contains(id) {
                        hide_below = Some(*depth);
                    } else {
                        let has_child = self.tree.get(i + 1).is_some_and(|n| match n {
                            TreeRow::Folder { depth: d, .. } => d > depth,
                            TreeRow::Page(p) => p.depth + 1 > *depth,
                        });
                        if !has_child {
                            out.push(Vis::Empty(*id, *depth));
                        }
                    }
                }
                TreeRow::Page(p) => {
                    out.push(Vis::Page(page_i));
                    // A report's later sheets: pages of the Book, each its own row after the report's.
                    if let Some(n) = self.reports.get(&p.id).map(Vec::len).filter(|n| *n > 1) {
                        out.extend((1..n).map(|k| Vis::Sheet(page_i, k)));
                    }
                    page_i += 1;
                }
            }
        }
        self.visible = out;
        self.folders_present = self.tree.iter().any(|r| matches!(r, TreeRow::Folder { .. }));
    }

    /// Whether the project has folders (the list is then a tree).
    fn has_folders(&self) -> bool {
        self.folders_present
    }

    /// The folder new pages and folders go in: the cursor row's, else the active page's.
    pub fn target_folder(&self) -> Option<FolderId> {
        let row = self.cursor.or_else(|| self.active.and_then(|a| self.index_of(a)));
        row.and_then(|i| self.rows.get(i)).and_then(|r| r.folder)
    }

    /// Open the rename field on folder `folder` with its name selected.
    pub fn start_folder_rename(&mut self, folder: FolderId) {
        let name = self.tree.iter().find_map(|r| match r {
            TreeRow::Folder { id, name, .. } if *id == folder => Some(name.clone()),
            _ => None,
        });
        if let Some(name) = name {
            self.folder_rename = Some(InPlace { of: folder, text: name.clone(), error: None, old: name });
        }
    }

    /// Forget the project (it was closed).
    pub fn clear(&mut self) {
        *self = ProjectPanel { tab: self.tab, folded: std::mem::take(&mut self.folded), ..ProjectPanel::default() };
    }

    /// The row being dragged and the gap it would land in (0 = before the first row), if any.
    pub fn dragging(&self) -> Option<(PageId, Option<usize>)> {
        self.drag.as_ref().map(|d| (d.page, d.gap))
    }

    /// The row index of `page`.
    pub fn index_of(&self, page: PageId) -> Option<usize> {
        self.rows.iter().position(|r| r.id == page)
    }

    /// Open the rename field on `page` with its title selected.
    /// Open `page`'s number field in place (a Checks row's **Renumber…**).
    pub fn start_number_edit(&mut self, page: PageId) {
        if let Some(i) = self.index_of(page) {
            let number = self.rows.get(i).map(|r| r.number.clone()).unwrap_or_default();
            self.number_edit = Some(InPlace { of: page, text: number.clone(), error: None, old: number });
            self.cursor = Some(i);
            self.reveal = Some(i);
        }
    }

    pub fn start_rename(&mut self, page: PageId) {
        if let Some(i) = self.index_of(page) {
            let title = self.rows.get(i).map(|r| r.title.clone()).unwrap_or_default();
            self.rename = Some(Rename { page, text: title.clone(), error: None, old: title });
            self.cursor = Some(i);
            self.reveal = Some(i);
        }
    }

    /// Scroll `page`'s row into view on the next frame.
    pub fn reveal(&mut self, page: PageId) {
        self.reveal = self.index_of(page);
    }

    /// Pick `page`'s row and scroll it into view on the next frame.
    pub(crate) fn pick(&mut self, page: PageId) {
        // A search may hide it, or a folded folder.
        if let Some(i) = self.index_of(page).filter(|i| !self.visible.contains(&Vis::Page(*i))) {
            self.find.clear();
            self.folded.clear();
            self.relayout();
            debug_assert!(self.visible.contains(&Vis::Page(i)));
        }
        self.reveal(page);
        self.cursor = self.index_of(page);
        self.picked.click(page);
        self.armed = true;
    }

    /// The pages listed, in the order they stand: what a range picked with Shift runs over.
    fn shown_pages(&self) -> Vec<PageId> {
        let page = |v: &Vis| match v {
            Vis::Page(i) => self.rows.get(*i).map(|r| r.id),
            _ => None,
        };
        self.visible.iter().filter_map(page).collect()
    }

    /// The pages picked, in book order.
    fn picked_pages(&self) -> Vec<PageId> {
        self.rows.iter().map(|r| r.id).filter(|p| self.picked.contains(*p)).collect()
    }

    /// The row the header's Move and Preview act on: the cursor row, else the active row.
    fn target(&self) -> Option<usize> {
        self.cursor.or_else(|| self.active.and_then(|a| self.index_of(a)))
    }

    /// The body of the tab shown ([`ProjectPanel::tab`]) in the shell's left panel (Pages,
    /// Devices, History) or drawer (Checks). Returns the actions asked for this frame.
    pub fn show(&mut self, ui: &mut egui::Ui, header: &Header) -> Vec<Action> {
        let mut out = Vec::new();
        let t = crate::shell::left::colours();
        let panel_rect = ui.max_rect();
        let writable = header.name.is_some() && !header.read_only;
        if header.name.is_none() {
            ecad_widgets::prim::read_value(ui, tr!("pages.project_panel.no_project_open"));
            self.rows_drawn = 0;
            return out;
        }
        // The branch bar on a branch other than main.
        if let Some(bar) = &header.branch_bar {
            let shown = egui::Frame::NONE.fill(t.chrome_dark).inner_margin(egui::Margin::symmetric(6, 3)).show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    let bar_label = ui.add(egui::Label::new(RichText::new(bar).small().strong()).wrap());
                    ecad_widgets::prim::author_id(&bar_label, "ecad.project.branch");
                    let parent = header.parent.clone().unwrap_or_else(|| "main".into());
                    let branch = header.branch.clone().unwrap_or_default();
                    let can = writable && !header.read_only;
                    let merge = ui
                        .add_enabled(
                            can,
                            egui::Button::new(RichText::new(tr!("history.panel.merge_into_parent", parent = parent.to_string())).small()),
                        )
                        .on_hover_text(tr!("pages.project_panel.bring_this_branch_s_changes_into", parent = parent.to_string()));
                    ecad_widgets::prim::author_id(&merge, "ecad.project.branch.merge");
                    if merge.clicked() {
                        out.push(Action::History(crate::history::panel::Do::AskMerge(crate::history::merge_dialog::MergeTarget::new(
                            branch.clone(),
                            Some(parent.clone()),
                        ))));
                    }
                    let update = ui
                        .add_enabled(
                            can,
                            egui::Button::new(RichText::new(tr!("history.panel.update_from_parent", parent = parent.to_string())).small()),
                        )
                        .on_hover_text(tr!("pages.project_panel.bring_parent_s_changes_into_this", parent = parent.to_string()));
                    ecad_widgets::prim::author_id(&update, "ecad.project.branch.update");
                    if update.clicked() {
                        out.push(Action::History(crate::history::panel::Do::AskMerge(crate::history::merge_dialog::MergeTarget::new(
                            parent.clone(),
                            Some(branch.clone()),
                        ))));
                    }
                });
            });
            let r = shown.response.rect;
            ui.painter().rect_filled(Rect::from_min_size(r.min, vec2(ecad_widgets::tokens::line::CURRENT_BAR_PX, r.height())), 0.0, t.accent);
        }
        // The revision opened read-only is said in the bottom bar, with Back to current, in every workspace.
        // Writes are off while an issued revision is open read-only.
        let writable = writable && self.revision.is_none();
        match self.tab {
            Tab::Devices => {
                out.extend(self.devices.show_panel(ui, writable));
                self.rows_drawn = 0;
                return out;
            }
            Tab::Checks => {
                out.extend(self.checks.show(ui, writable));
                self.rows_drawn = 0;
                return out;
            }
            Tab::History => {
                // Writes are off while a point is shown read-only, as for the revision view.
                out.extend(self.history.show(ui, writable, header.read_only, header));
                self.rows_drawn = 0;
                return out;
            }
            Tab::Pages => {}
        }
        if self.followed != self.active {
            self.followed = self.active;
            if let Some(open) = self.active.filter(|_| self.picked.keys().len() == 1) {
                self.picked.click(open);
            }
        }
        self.keyboard(ui, writable, &mut out);

        // Find a page, and beside it the view switch.
        let before = self.find.clone();
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            let gap = ecad_widgets::tokens::space::S;
            ecad_widgets::prim::Field::new(&mut self.find, ecad_widgets::prim::FieldKind::Search, crate::text::label(FIND))
                .placeholder(crate::text::label(FIND))
                .width(ui.available_width() - gap - 2.0 * VIEW_BUTTON)
                .show(ui);
            ui.add_space(gap);
            for thumbnails in [false, true] {
                let glyph: crate::shell::left::Glyph = if thumbnails { crate::shell::glyphs::thumbs } else { crate::shell::glyphs::list };
                let label = if thumbnails { crate::text::label(VIEW_THUMBS) } else { crate::text::label(VIEW_LIST) };
                let (at, _) = ui.allocate_exact_size(egui::Vec2::splat(VIEW_BUTTON), Sense::hover());
                if crate::shell::left::glyph_button(ui, at, label, self.thumbnails == thumbnails, false, glyph).clicked() {
                    self.thumbnails = thumbnails;
                }
            }
        });
        if self.find != before {
            self.relayout();
        }
        ui.add_space(ecad_widgets::tokens::space::XS);
        for w in &header.warnings {
            ui.add(egui::Label::new(RichText::new(w).small().color(t.warn)).wrap());
        }
        if header.sample && ui.add(ecad_widgets::prim::Button::new(tr!("shell.app.use_this_sample")).small()).clicked() {
            out.push(Action::UseSample);
        }
        if let Some(n) = &self.note {
            ui.label(RichText::new(n).small().color(t.text_dim));
        }
        let rh = self.row_h();
        // The footer under the rows: how many pages are picked when several are, then New page and New folder.
        let footer_h = 36.0_f32.max(self.footer_need);
        let n = self.visible.len();
        // A card too short for a row, the page bar and New page under them keeps the list: New page is on the ribbon too.
        let has_footer = ui.available_height() >= least_list(ui, n, rh, footer_h);
        let footer_h = if has_footer { footer_h } else { 0.0 };
        let list_h = (ui.available_height() - footer_h).max(rh);
        let list_end = (ui.cursor().top() + list_h).min(panel_rect.bottom() - footer_h);

        // The rows, virtualised: only the visible ones are laid out.
        let reveal = self.reveal.take().and_then(|pi| self.visible.iter().position(|v| *v == Vis::Page(pi)));
        // Rows are exactly rh apart (the reveal and drag maths count on it).
        ui.spacing_mut().item_spacing.y = 0.0;
        let mut drawn = 0;
        let dragging = self.drag.is_some();
        let list_id = egui::Id::unique("ecad.project.list");
        let list = ui
            .allocate_ui(vec2(ui.available_width(), list_h), |ui| {
                let clip = ui.clip_rect();
                ui.set_clip_rect(Rect::from_min_max(clip.min, pos2(clip.right(), clip.bottom().min(list_end))));
                ecad_widgets::paging::rows(ui, list_id, n, rh, reveal, |ui, range| {
                    // Rows are as wide as the panel (the content never widens it).
                    ui.set_max_width(panel_rect.width());
                    let mut first_top: Option<f32> = None;
                    for vi in range.clone() {
                        let Some(vis) = self.visible.get(vi).copied() else { continue };
                        drawn += 1;
                        let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), rh), Sense::click_and_drag());
                        first_top.get_or_insert(rect.top() - vi as f32 * rh);
                        match vis {
                            Vis::Page(i) => {
                                let Some(row) = self.rows.get(i).cloned() else { continue };
                                let indent = if self.has_folders() && self.find.trim().is_empty() { row.depth as f32 * INDENT } else { 0.0 };
                                let inner = Rect::from_min_max(pos2(rect.left() + indent, rect.top()), rect.max);
                                self.row(ui, inner, resp, i, &row, writable, &mut out);
                            }
                            Vis::Folder(ti) => {
                                if let Some(TreeRow::Folder { id, name, depth, pages, .. }) = self.tree.get(ti).cloned() {
                                    self.folder_row(ui, rect, resp, (id, &name, depth, pages), writable, &mut out);
                                }
                            }
                            Vis::Sheet(i, k) => {
                                let Some(row) = self.rows.get(i).cloned() else { continue };
                                let indent = if self.has_folders() && self.find.trim().is_empty() { row.depth as f32 * INDENT } else { 0.0 };
                                let inner = Rect::from_min_max(pos2(rect.left() + indent, rect.top()), rect.max);
                                self.sheet_row(ui, inner, resp, (&row, k), writable, &mut out);
                            }
                            Vis::Empty(id, depth) => {
                                empty_menu(&resp, Some(id), writable, &mut out);
                                let x = rect.left() + depth as f32 * INDENT + INDENT + 4.0;
                                ui.painter().text(
                                    pos2(x, rect.center().y),
                                    egui::Align2::LEFT_CENTER,
                                    "(empty)",
                                    egui::TextStyle::Monospace.resolve(ui.style()),
                                    t.text_faint,
                                );
                            }
                        }
                    }
                    // The insertion line of a drag in progress.
                    if let (Some(g), Some(top)) = (self.drag.as_ref().filter(|d| d.onto.is_none()).and_then(|d| d.gap), first_top) {
                        let y = top + g as f32 * rh;
                        let r = ui.max_rect();
                        ui.painter().hline(r.x_range(), y, Stroke::new(ecad_widgets::tokens::line::EMPHASIS_PX, t.accent));
                    }
                    first_top
                })
            })
            .inner;
        self.rows_drawn = drawn;
        // The empty space under the rows: right-click for a new page or folder at the top level.
        if let Some(top) = list.inner {
            let r = list.rect;
            let below = Rect::from_min_max(pos2(r.left(), (top + n as f32 * rh).max(r.top())), r.max);
            if below.height() > 4.0 {
                let resp = ui.interact(below, egui::Id::unique("ecad.project.empty"), Sense::click());
                if resp.clicked() {
                    self.picked.clear();
                }
                empty_menu(&resp, None, writable, &mut out);
            }
        }

        // Dragging: where the row would land, auto-scroll near the edges, drop or cancel.
        if let Some(mut d) = self.drag.clone() {
            let pointer = ui.ctx().pointer_latest_pos();
            let inside = pointer.filter(|p| list.rect.contains(*p));
            d.gap = match (inside, list.inner) {
                (Some(p), Some(top)) => Some((((p.y - top) / rh).round().max(0.0) as usize).min(n)),
                _ => None,
            };
            // Over the middle of a folder row: into that folder.
            d.onto = match (inside, list.inner) {
                (Some(p), Some(top)) => {
                    let f = (p.y - top) / rh;
                    let (row, frac) = (f.floor().max(0.0) as usize, f - f.floor());
                    match self.visible.get(row) {
                        Some(Vis::Folder(ti)) if (0.25..0.75).contains(&frac) => match self.tree.get(*ti) {
                            Some(TreeRow::Folder { id, .. }) => Some(*id),
                            _ => None,
                        },
                        _ => None,
                    }
                }
                _ => None,
            };
            if let Some(p) = inside {
                let edge = 24.0;
                let (up, down) = (p.y < list.rect.top() + edge, p.y > list.rect.bottom() - edge);
                if ecad_widgets::paging::LongLists::shown(ui.ctx()) == ecad_widgets::paging::LongLists::Pages {
                    // Held at the edge, a drag turns the page.
                    let pages = list.pager.pages;
                    if up || down {
                        ecad_widgets::paging::turn(ui.ctx(), list_id, if up { -1 } else { 1 }, pages, 0.7);
                    }
                } else if up {
                    ui.scroll_with_delta(vec2(0.0, rh));
                } else if down {
                    ui.scroll_with_delta(vec2(0.0, -rh));
                }
                ui.ctx().request_repaint();
            }
            let released = ui.input(|i| i.pointer.any_released());
            let esc = crate::shell::keys::escape_pressed(ui.ctx());
            if esc {
                self.drag = None;
            } else if released {
                self.drag = None;
                if let Some(folder) = d.folder {
                    let parent = d.onto.or_else(|| d.gap.and_then(|g| self.folder_at_gap(g)));
                    // Onto itself is sent too, so the command says why it is refused.
                    if parent == Some(folder) || parent != self.parent_of(folder) {
                        out.push(Action::MoveFolder { folder, parent });
                    }
                } else if let Some(f) = d.onto {
                    out.push(Action::MoveInto { pages: d.pages, folder: Some(f), index: None });
                } else if let Some(g) = d.gap {
                    let (folder, index) = self.place_at_gap(g, &d.pages);
                    out.push(Action::MoveInto { pages: d.pages, folder, index });
                }
            } else if dragging {
                if let Some(p) = inside.filter(|_| d.folder.is_none()) {
                    ecad_widgets::table::drop_words(ui, list_id, p, &self.drop_said(&d), true);
                }
                self.drag = Some(d);
            }
        }

        if has_footer {
            // Under the rows and, where there is one, their page bar.
            self.footer(ui, panel_rect, writable, ui.cursor().top().max(list.rect.bottom()).min(list_end), &mut out);
        }

        // A click elsewhere (the drawing) disarms the panel.
        if ui.input(|i| i.pointer.any_pressed()) && ui.ctx().pointer_interact_pos().is_some_and(|p| !panel_rect.contains(p)) {
            self.armed = false;
        }
        out
    }

    /// The parent of `folder`.
    fn parent_of(&self, folder: FolderId) -> Option<FolderId> {
        self.tree.iter().find_map(|r| match r {
            TreeRow::Folder { id, parent, .. } if *id == folder => *parent,
            _ => None,
        })
    }

    /// The folder a row dropped in gap `g` lands in: the folder of the row after the gap (a page's
    /// folder; for a folder row, its parent, after that parent's pages; an `(empty)` line's
    /// folder), else of the row before it.
    fn folder_at_gap(&self, g: usize) -> Option<FolderId> {
        let of = |v: Option<&Vis>| match v {
            Some(Vis::Page(i) | Vis::Sheet(i, _)) => Some(self.rows.get(*i).and_then(|r| r.folder)),
            Some(Vis::Folder(ti)) => match self.tree.get(*ti) {
                Some(TreeRow::Folder { parent, .. }) => Some(*parent),
                _ => None,
            },
            Some(Vis::Empty(f, _)) => Some(Some(*f)),
            None => None,
        };
        of(self.visible.get(g)).or_else(|| of(g.checked_sub(1).and_then(|i| self.visible.get(i)))).flatten()
    }

    /// What letting go of the pages dragged does now: `3 pages into Power`, or how many they are.
    fn drop_said(&self, d: &Drag) -> String {
        let pages = tr!("library.review.n_page", n = d.pages.len() as u64);
        let onto = self.tree.iter().find_map(|r| match r {
            TreeRow::Folder { id, name, .. } if Some(*id) == d.onto => Some(name.clone()),
            _ => None,
        });
        match onto {
            Some(folder) => tr!("pages.browser.pages_into_folder", pages = pages, folder = folder),
            None => pages,
        }
    }

    /// Where `pages` dropped in gap `g` go: their folder and the 1-based place of the first among that folder's
    /// pages (`None`: the end), with `pages` themselves left out of the count.
    fn place_at_gap(&self, g: usize, pages: &[PageId]) -> (Option<FolderId>, Option<usize>) {
        let folder = self.folder_at_gap(g);
        let moved: BTreeSet<PageId> = pages.iter().copied().collect();
        // The first page under the gap that stays: a report's sheets and the pages dragged are passed over.
        let under = self.visible.iter().skip(g).map_while(|v| match v {
            Vis::Page(i) => self.rows.get(*i).filter(|r| r.folder == folder).map(|r| Some(r.id)),
            Vis::Sheet(..) => Some(None),
            Vis::Folder(_) | Vis::Empty(..) => None,
        });
        let before = under.flatten().find(|p| !moved.contains(p));
        let staying = self.rows.iter().filter(|r| r.folder == folder && !moved.contains(&r.id));
        let index = before.map(|b| staying.take_while(|r| r.id != b).count() + 1);
        (folder, index)
    }

    /// One folder row: chevron, name, its start number; click folds, double-click renames, drag moves it,
    /// right-click offers the folder's actions.
    fn folder_row(
        &mut self, ui: &mut egui::Ui, rect: Rect, resp: egui::Response, (id, name, depth, pages): (FolderId, &str, usize, usize), writable: bool,
        out: &mut Vec<Action>,
    ) {
        let t = crate::shell::left::colours();
        let label = folder_label(name, pages);
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &label));
        let p = ui.painter_at(rect);
        let target = self.drag.as_ref().and_then(|d| d.onto) == Some(id);
        if target {
            p.rect_stroke(rect.shrink(0.5), 0.0, Stroke::new(ecad_widgets::tokens::line::HAIRLINE_PX, t.accent), egui::StrokeKind::Inside);
        } else if resp.hovered() {
            p.rect_filled(rect, 0.0, t.chrome);
        }
        let x = rect.left() + (depth.saturating_sub(1)) as f32 * INDENT + 2.0;
        let y = rect.center().y;
        let ink = |c| ecad_widgets::color(c);
        let s = ecad_widgets::SHELL;
        let chev = Rect::from_min_size(pos2(x, y - 5.0), egui::Vec2::splat(CHEVRON));
        let folded = self.folded.contains(&id);
        ecad_widgets::icons::paint(&p, chev, if folded { Icon::ChevronRight } else { Icon::ChevronDown }, ink(s.text_3));
        // A folder is its icon, its name, its start number and a +.
        let folder = Rect::from_min_size(pos2(chev.right() + 6.0, y - 7.0), egui::Vec2::splat(MARK));
        ecad_widgets::icons::paint(&p, folder, Icon::Folder, ink(s.text_3));
        let font = crate::shell::bar::font(ui, ecad_widgets::tokens::ui_type::BODY_EMPHASIS);
        if self.folder_rename.as_ref().is_some_and(|r| r.of == id) {
            let field = Rect::from_min_max(pos2(folder.right() + 6.0, rect.top() + 4.0), pos2(rect.right() - 4.0, rect.bottom() - 4.0));
            self.folder_field(ui, field, out);
            return;
        }
        // The start number field over the row's right part.
        if self.start_edit.as_ref().is_some_and(|r| r.of == id) {
            let field = Rect::from_min_max(pos2(rect.right() - 90.0, rect.top() + 4.0), pos2(rect.right() - 4.0, rect.bottom() - 4.0));
            self.start_field(ui, field, out);
        }
        let add = Rect::from_center_size(pos2(rect.right() - 10.0, y), egui::Vec2::splat(ADD_BUTTON));
        // `Start number: 200`, or a dash while it has none, at the right; a card with no room for both cuts the name.
        let small = crate::shell::bar::font(ui, ecad_widgets::tokens::ui_type::SMALL);
        let start = self.starts.get(&id).map_or(NO_START, String::as_str).to_string();
        let start =
            p.text(pos2(add.left() - 6.0, y), egui::Align2::RIGHT_CENTER, tr!("pages.browser.start_number_is", number = start), small, ink(s.text_3));
        let room = (start.left() - folder.right() - 14.0).max(0.0);
        let shown = cut(ui, name, &font, room);
        p.text(pos2(folder.right() + 6.0, y), egui::Align2::LEFT_CENTER, shown, font, ink(s.text_2));
        // The +: a new page in this group (added after the row, so it takes the click first).
        let add_label = add_in_label(name);
        if crate::shell::bar::icon_button(ui, add, Icon::Plus, &add_label, 12.0, writable).clicked() {
            out.push(Action::NewPageIn(Some(id)));
            return;
        }
        if resp.drag_started() && writable {
            self.drag = Some(Drag { page: PageId(0), pages: Vec::new(), gap: None, folder: Some(id), onto: None });
        }
        if resp.double_clicked() || resp.triple_clicked() {
            if writable {
                self.start_folder_rename(id);
            }
        } else if resp.clicked() {
            self.armed = true;
            self.toggle_fold(id);
        }
        menu_of(&resp, |ui| {
            if ui.add_enabled(writable, egui::Button::new(tr!("pages.project_panel.new_page_here"))).clicked() {
                out.push(Action::NewPageIn(Some(id)));
                ui.close();
            }
            if ui.add_enabled(writable, egui::Button::new(crate::text::label(NEW_SUB_FOLDER))).clicked() {
                out.push(Action::NewFolder(Some(id)));
                ui.close();
            }
            if ui.add_enabled(writable, egui::Button::new(tr!("commands.actions.rename")).shortcut_text("F2")).clicked() {
                self.start_folder_rename(id);
                ui.close();
            }
            if ui.add_enabled(writable, egui::Button::new(tr!("pages.project_panel.delete_folder"))).clicked() {
                out.push(Action::DeleteFolder(id));
                ui.close();
            }
            // Renumber with this folder chosen.
            if ui.add_enabled(writable, egui::Button::new(tr!("pages.project_panel.renumber_in_this_folder"))).clicked() {
                out.push(Action::RenumberFolder(id));
                ui.close();
            }
            // The folder's start number, and its pages
            // renumbered from it.
            if ui.add_enabled(writable, egui::Button::new(crate::text::label(START_NUMBER))).clicked() {
                let text = self.starts.get(&id).cloned().unwrap_or_default();
                self.start_edit = Some(InPlace { of: id, text: text.clone(), error: None, old: text });
                ui.close();
            }
            if ui.add_enabled(writable, egui::Button::new(crate::text::label(RENUMBER_PAGES))).clicked() {
                out.push(Action::RenumberPages(Some(id)));
                ui.close();
            }
        });
    }

    /// The folder-name field over a folder row: Enter renames, Esc cancels.
    fn folder_field(&mut self, ui: &mut egui::Ui, rect: Rect, out: &mut Vec<Action>) {
        let Some(r) = &mut self.folder_rename else { return };
        if let Some((text, done)) = in_place(ui, rect, "ecad.project.foldername", crate::text::label(FOLDER_NAME), r) {
            let folder = r.of;
            if done {
                out.push(Action::RenameFolder(folder, text));
            } else {
                self.folder_rename = None;
            }
        }
    }

    /// The start-number field on a folder row: Enter writes it (empty clears), Esc
    /// cancels.
    fn start_field(&mut self, ui: &mut egui::Ui, rect: Rect, out: &mut Vec<Action>) {
        let Some(r) = &mut self.start_edit else { return };
        let folder = r.of;
        let id = format!("ecad.book.folder.start.{}", folder.hex());
        if let Some((text, done)) = in_place(ui, rect, &id, tr!("pages.add_page.start_number"), r) {
            if done {
                let t = text.trim().to_string();
                out.push(Action::SetFolderStart(folder, Some(t).filter(|t| !["", "-", NO_START].contains(&t.as_str()))));
            } else {
                self.start_edit = None;
            }
        }
    }

    /// The page-number field over a row's number: Enter writes it, Esc cancels.
    fn number_field(&mut self, ui: &mut egui::Ui, rect: Rect, out: &mut Vec<Action>) {
        let Some(r) = &mut self.number_edit else { return };
        if let Some((text, done)) = in_place(ui, rect, "ecad.project.number", crate::text::label(NUMBER), r) {
            let page = r.of;
            if done {
                out.push(Action::SetNumber(page, text));
            } else {
                self.number_edit = None;
            }
        }
    }

    /// Whether a row of page `id` is lit as picked. A report has a row for each of its sheets: with that open page alone
    /// picked, only the row `shown` is lit; otherwise every row of a page picked is.
    fn lit(&self, id: PageId, shown: bool) -> bool {
        self.picked.contains(id) && (shown || self.active != Some(id) || self.picked.keys().len() > 1)
    }

    /// Sheet `k` (0-based, after the first) of report `row`: a page row of the Book with the sheet's own number and the
    /// report's title. A click shows it. It is picked, dragged and renamed with its report, never apart from it.
    fn sheet_row(&mut self, ui: &mut egui::Ui, rect: Rect, resp: egui::Response, (row, k): (&PageRow, usize), writable: bool, out: &mut Vec<Action>) {
        let t = crate::shell::left::colours();
        let s = ecad_widgets::SHELL;
        let shown = self.active == Some(row.id) && self.sheets.page == Some(row.id) && self.sheets.shown == k;
        let number = self.reports.get(&row.id).and_then(|n| n.get(k)).cloned().unwrap_or_default();
        let label = row_label(&number, &row.title);
        let picked = self.lit(row.id, shown);
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, shown || picked, &label));
        let full = Rect::from_min_max(pos2(ui.max_rect().left(), rect.top()), rect.max);
        let p = ui.painter_at(full);
        ground(&p, full, shown, picked, resp.hovered());
        let y = rect.center().y;
        let mut x = type_icon(&p, rect, row, t.text_dim);
        if self.thumbnails {
            let thumb = Rect::from_min_size(pos2(x, y - THUMB.y / 2.0), THUMB);
            crate::shell::glyphs::thumbnail(
                &p,
                thumb,
                ecad_widgets::color(s.page.sheet),
                ecad_widgets::color(s.page.ink_2),
                shown.then_some(t.accent),
            );
            x = thumb.right() + 8.0;
        }
        let font = crate::shell::bar::font(ui, ecad_widgets::tokens::ui_type::BODY);
        let num = p.text(pos2(x, y), egui::Align2::LEFT_CENTER, padded(&number), font.clone(), if shown { t.accent_text } else { t.text_dim });
        let room = (rect.right() - 4.0 - num.right() - 8.0).max(0.0);
        let title = cut(ui, &row.title, &font, room);
        p.text(pos2(num.right() + 8.0, y), egui::Align2::LEFT_CENTER, title, font, t.text);
        if resp.clicked() {
            let keys = ui.input(|i| i.modifiers);
            let pages = self.shown_pages();
            self.picked.press(row.id, keys, &pages);
            if !shown && !keys.command && !keys.shift {
                out.push(Action::OpenSheet(row.id, k));
            }
        }
        if self.revision.is_none() {
            self.page_menu(&resp, row, writable, out);
        }
    }

    /// One row: the icon of its type, thumbnail (in thumbnail view), number, title and states, and its clicks. The open
    /// page has a bar at its left, a blue outline on its thumbnail and a blue number; a page picked is lit, as in any list.
    #[allow(clippy::too_many_arguments)]
    fn row(&mut self, ui: &mut egui::Ui, rect: Rect, resp: egui::Response, i: usize, row: &PageRow, writable: bool, out: &mut Vec<Action>) {
        let t = crate::shell::left::colours();
        let s = ecad_widgets::SHELL;
        // A report's row is its first sheet: current only while that sheet is shown.
        let active = self.active == Some(row.id) && !(self.sheets.page == Some(row.id) && self.sheets.shown > 0);
        let picked = self.lit(row.id, active);
        let label = row_label(&row.number, &row.title);
        let resp = if row.duplicate {
            resp.on_hover_text(tr!("pages.project_panel.two_pages_are_numbered_number", number = row.number.to_string()))
        } else {
            resp
        };
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, active || picked, &label));
        // The row's ground runs under the indent too.
        let full = Rect::from_min_max(pos2(ui.max_rect().left(), rect.top()), rect.max);
        let p = ui.painter_at(full);
        let dragging = self.drag.as_ref().is_some_and(|d| d.pages.contains(&row.id));
        ground(&p, full, active, picked, resp.hovered());
        if self.armed && self.cursor == Some(i) {
            p.rect_stroke(full.shrink(0.5), 0.0, Stroke::new(ecad_widgets::tokens::line::HAIRLINE_PX, t.accent), egui::StrokeKind::Inside);
        }
        let fade = |c: Color32| if dragging { c.gamma_multiply(ecad_widgets::tokens::fade::HALF) } else { c };
        let y = rect.center().y;
        let mut x = type_icon(&p, rect, row, fade(t.text_dim));
        if self.thumbnails {
            let thumb = Rect::from_min_size(pos2(x, y - THUMB.y / 2.0), THUMB);
            let outline = active.then_some(t.accent);
            crate::shell::glyphs::thumbnail(&p, thumb, ecad_widgets::color(s.page.sheet), ecad_widgets::color(s.page.ink_2), outline);
            x = thumb.right() + 8.0;
        }
        let font = crate::shell::bar::font(ui, ecad_widgets::tokens::ui_type::BODY);
        // Two pages shown with one number: the number in `ecad.orphan`.
        let number_colour = if row.duplicate {
            t.error
        } else if active {
            t.accent_text
        } else {
            t.text_dim
        };
        let num = p.text(pos2(x, y), egui::Align2::LEFT_CENTER, padded(&row.number), font.clone(), fade(number_colour));
        let previewed = self.previewed == Some(row.id);
        let changed = self.changed.contains(&row.id);
        let right = rect.right() - if previewed { 18.0 } else { 4.0 } - if changed { 12.0 } else { 0.0 };
        if changed {
            // Changed while elsewhere: a dot in the change tint (`accent_text`).
            p.circle_filled(pos2(right + 6.0, y), 3.0, t.accent_text);
        }
        if previewed {
            let r = Rect::from_center_size(pos2(rect.right() - 10.0, y), egui::Vec2::splat(ecad_widgets::tokens::space::L));
            ecad_widgets::icons::paint(&p, r, Icon::Eye, t.text_dim);
        }

        if self.number_edit.as_ref().is_some_and(|r| r.of == row.id) {
            let field = Rect::from_min_max(pos2(x, rect.top() + 4.0), pos2(num.right() + 6.0, rect.bottom() - 4.0));
            self.number_field(ui, field, out);
        }
        let title_x = num.right() + 8.0;
        let renaming = self.rename.as_ref().is_some_and(|r| r.page == row.id);
        if renaming {
            let field = Rect::from_min_max(pos2(title_x, rect.top() + 4.0), pos2(right, rect.bottom() - 4.0));
            self.rename_field(ui, field, out);
            return;
        }
        let mut title = row.title.clone();
        if row.unavailable {
            title.push_str(" (unavailable)");
        }
        let width = (right - title_x).max(0.0);
        let shown = cut(ui, &title, &font, width);
        let was_cut = shown != title;
        p.text(pos2(title_x, y), egui::Align2::LEFT_CENTER, shown, font, fade(t.text));

        // A title cut with `…` shows in full on hover.
        let resp = if was_cut {
            resp.on_hover_text(tr!("pages.project_panel.page_number_title", number = row.number.to_string(), title = row.title.to_string()))
        } else {
            resp
        };
        if self.revision.is_some() {
            // A revision opened read-only: a click previews the page as it was.
            if resp.clicked() {
                out.push(Action::RevisionPage(row.id));
            }
            return;
        }
        if resp.drag_started() && writable {
            self.picked.hold(row.id);
            self.drag = Some(Drag { page: row.id, pages: self.picked_pages(), gap: None, folder: None, onto: None });
        }
        // A click just before a double-click makes egui count three: either renames. On the
        // number, it edits the number.
        if resp.double_clicked() || resp.triple_clicked() {
            let on_number = resp.interact_pointer_pos().is_some_and(|p| p.x < num.right());
            if writable && on_number {
                self.number_edit = Some(InPlace { of: row.id, text: row.number.clone(), error: None, old: row.number.clone() });
            } else if writable {
                self.start_rename(row.id);
            }
        } else if resp.clicked() {
            self.armed = true;
            self.cursor = Some(i);
            let keys = ui.input(|i| i.modifiers);
            let pages = self.shown_pages();
            self.picked.press(row.id, keys, &pages);
            if !active && !keys.command && !keys.shift {
                out.push(Action::Open(row.id));
            }
        }
        if resp.secondary_clicked() {
            self.armed = true;
            self.cursor = Some(i);
        }
        self.page_menu(&resp, row, writable, out);
    }

    /// The right-click menu of page `row`. Open, Rename, Page properties and Preview are of that page; Move to folder,
    /// Duplicate and Delete take every page picked. A page that is not picked is picked alone first.
    fn page_menu(&mut self, resp: &egui::Response, row: &PageRow, writable: bool, out: &mut Vec<Action>) {
        if resp.secondary_clicked() {
            self.picked.hold(row.id);
        }
        menu_of(resp, |ui| {
            let mut item = |ui: &mut egui::Ui, on: bool, words: &str, does: Action| {
                if ui.add_enabled(on, egui::Button::new(words)).clicked() {
                    out.push(does);
                    ui.close();
                }
            };
            item(ui, true, tr!("agent.busy.open"), Action::Open(row.id));
            item(ui, writable, tr!("commands.actions.rename"), Action::RenameInBox(row.id));
            item(ui, true, tr!("commands.actions.page_properties"), Action::PageProperties(row.id));
            item(ui, true, tr!("commands.actions.preview"), Action::Preview(row.id));
            ui.separator();
            item(ui, writable, tr!("pages.project_panel.new_page_here"), row.folder.map_or(Action::New, |f| Action::NewPageIn(Some(f))));
            item(ui, writable, tr!("pages.add_page.new_folder"), Action::NewFolder(row.folder));
            let picked = self.picked_pages();
            ui.add_enabled_ui(writable, |ui| {
                ui.menu_button(crate::text::label(MOVE_TO_FOLDER), |ui| {
                    for r in &self.tree {
                        let TreeRow::Folder { id, name, depth, .. } = r else { continue };
                        let words = format!("{}{name}", "    ".repeat(depth.saturating_sub(1)));
                        item(ui, true, &words, Action::MoveInto { pages: picked.clone(), folder: Some(*id), index: None });
                    }
                    item(ui, true, tr!("pages.add_page.no_folder"), Action::MoveInto { pages: picked.clone(), folder: None, index: None });
                });
            });
            ui.separator();
            let one = <[PageId; 1]>::try_from(picked.as_slice()).ok();
            let duplicate = ui.add_enabled(writable && one.is_some(), egui::Button::new(crate::text::label(DUPLICATE)));
            let why = if writable { tr!("pages.browser.pick_one_page") } else { crate::text::label(READ_ONLY) };
            if duplicate.on_disabled_hover_text(why).clicked()
                && let Some([page]) = one
            {
                out.push(Action::DuplicatePage(page));
                ui.close();
            }
            // Delete takes any page with what is drawn on it. Panel layout pages go with their enclosure, so they are asked
            // about, one enclosure at a time.
            let deletable = self.layout_of(&picked).is_some() || !picked.iter().any(|p| self.layouts.contains_key(p));
            let delete = ui.add_enabled(writable && deletable, egui::Button::new(crate::text::label(DELETE_PAGES)));
            let why = if writable { tr!("pages.browser.pick_one_enclosure") } else { crate::text::label(READ_ONLY) };
            if delete.on_disabled_hover_text(why).clicked() {
                // They stay picked until the answer is Yes.
                out.push(Action::DeletePages(picked));
                ui.close();
            }
        });
    }

    /// The enclosure whose layout every one of `pages` shows.
    pub(crate) fn layout_of(&self, pages: &[PageId]) -> Option<ecad_model::EnclosureId> {
        let of = *self.layouts.get(pages.first()?)?;
        pages.iter().all(|p| self.layouts.get(p) == Some(&of)).then_some(of)
    }

    /// The footer under the rows: how many pages are picked when several are, then New page (and its kinds) and New folder.
    fn footer(&mut self, ui: &mut egui::Ui, r: Rect, writable: bool, top: f32, out: &mut Vec<Action>) {
        let t = crate::shell::left::colours();
        let s = ecad_widgets::SHELL;
        let area = Rect::from_min_max(pos2(r.left() - 8.0, top.max(r.top())), pos2(r.right() + 8.0, r.bottom()));
        ui.painter().hline(area.x_range(), area.top() + 0.5, Stroke::new(ecad_widgets::tokens::line::HAIRLINE_PX, ecad_widgets::color(s.line)));
        let inner = area.shrink2(vec2(ecad_widgets::tokens::space::M, ecad_widgets::tokens::space::S));
        let read_only = if writable { None } else { Some(crate::text::label(READ_ONLY)) };
        crate::shell::in_rect(ui, inner, "ecad.book.footer", |ui| {
            ui.spacing_mut().item_spacing = egui::Vec2::splat(ecad_widgets::tokens::space::S);
            let top = ui.cursor().top();
            let n = self.picked.keys().len();
            if n > 1 {
                let words = tr!("pages.project_panel.n_selected", n = tr!("library.review.n_page", n = n as u64));
                ui.label(RichText::new(words).color(t.text_dim));
            }
            let line = ui.horizontal_wrapped(|ui| {
                let new_page = ecad_widgets::prim::Button::new(crate::text::label(NEW_PAGE)).small();
                let new_page = match read_only {
                    Some(why) => new_page.disabled(why),
                    None => new_page,
                };
                if ui.add(new_page).clicked() {
                    self.armed = true;
                    out.push(if self.has_folders() { Action::NewPageIn(self.target_folder()) } else { Action::New });
                }
                self.kinds_menu(ui, writable, out);
                let new_folder = ecad_widgets::prim::Button::new(crate::text::label(NEW_FOLDER)).kind(ecad_widgets::prim::Kind::Quiet).small();
                let new_folder = match read_only {
                    Some(why) => new_folder.disabled(why),
                    None => new_folder,
                };
                if ui.add(new_folder).clicked() {
                    self.armed = true;
                    out.push(Action::NewFolder(self.target_folder()));
                }
            });
            let need = line.response.rect.bottom() - top + 2.0 * ecad_widgets::tokens::space::S + 1.0;
            if need != self.footer_need {
                self.footer_need = need;
                ui.ctx().request_repaint();
            }
        });
    }

    /// New page of a kind: page, the generated kinds, terminal strips.
    fn kinds_menu(&mut self, ui: &mut egui::Ui, writable: bool, out: &mut Vec<Action>) {
        ui.add_enabled_ui(writable, |ui| {
            let menu = ui.menu_button(RichText::new("\u{25be}").small(), |ui| {
                if ui.button(tr!("cables.detail.page")).clicked() {
                    out.push(if self.has_folders() { Action::NewPageIn(self.target_folder()) } else { Action::New });
                    ui.close();
                }
                for &k in <ecad_model::GenKind as ecad_model::Word>::ALL {
                    let b = ui.button(k.title());
                    ecad_widgets::prim::author_id(&b, &format!("ecad.project.newpage.{}", ecad_model::Word::word(k)));
                    if b.clicked() {
                        out.push(Action::NewGenerated(k));
                        ui.close();
                    }
                    // Terminal strips after Terminal plan.
                    if k == ecad_model::GenKind::TerminalBlocks {
                        let b = ui.button(crate::text::label(ecad_electrical::terminal_strips::pages::TITLE));
                        ecad_widgets::prim::author_id(&b, "ecad.project.newpage.terminal_blocks-graphic");
                        if b.clicked() {
                            out.push(Action::NewStripPage);
                            ui.close();
                        }
                    }
                }
                // A panel layout page is made for a location: the picker's list of them.
                let b = ui.button(tr!("pages.project_panel.panel_layout_more"));
                ecad_widgets::prim::author_id(&b, "ecad.project.newpage.panel_layout");
                if b.clicked() {
                    out.push(Action::NewPanelLayout);
                    ui.close();
                }
            });
            let words = tr!("pages.project_panel.new_page_of_a_kind_page");
            menu.response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, words));
            ecad_widgets::prim::author_id(&menu.response, "ecad.project.newpage.kind");
            menu.response.on_hover_text(words);
        });
    }

    /// Ask to move row `from` to index `to` (0-based); the cursor follows it.
    fn move_row(&mut self, from: usize, to: usize, out: &mut Vec<Action>) {
        if let Some(r) = self.rows.get(from)
            && to < self.rows.len()
            && to != from
        {
            out.push(Action::Move(r.id, to + 1));
            self.cursor = Some(to);
            self.reveal = Some(to);
            self.armed = true;
        }
    }

    /// The rename field over a row's title: Enter or a click elsewhere renames, Esc cancels.
    fn rename_field(&mut self, ui: &mut egui::Ui, rect: Rect, out: &mut Vec<Action>) {
        let Some(r) = &mut self.rename else { return };
        let id = egui::Id::unique("ecad.project.rename");
        let error = r.error.is_some();
        let resp = InPlaceField::new(&mut r.text, id, crate::text::label(RENAME)).select(r.old.chars().count()).refused(error).show(ui, rect);
        if let Some(e) = &r.error {
            egui::Tooltip::always_open(ui.ctx().clone(), ui.layer_id(), id.with("error"), egui::PopupAnchor::Position(rect.left_bottom()))
                .show(|ui| ui.label(RichText::new(e).small().color(crate::shell::left::colours().error)));
        }
        if resp.lost_focus() {
            let esc = crate::shell::keys::escape_pressed(ui.ctx());
            // The key that ended the edit is the field's: the command line, laid out after
            // the panel, must not take it too (Enter there repeats the last command).
            ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter));
            crate::shell::keys::take_escape(ui.ctx());
            let page = r.page;
            let text = r.text.trim().to_string();
            let same = text == r.old;
            InPlaceField::close(ui.ctx(), id);
            if esc || same {
                self.rename = None;
            } else {
                // The app runs `renamepage`; a refusal reopens the field with the message.
                out.push(Action::Rename(page, text));
            }
        }
    }

    /// The keys the armed panel takes before the command line sees them.
    fn keyboard(&mut self, ui: &mut egui::Ui, writable: bool, out: &mut Vec<Action>) {
        if !self.armed || self.rename.is_some() || self.rows.is_empty() {
            return;
        }
        // An open menu and a drag have their own keys: Esc closes the one and gives up the other.
        if self.drag.is_some() || ecad_canvas::view::framework::widget_has_keyboard(ui.ctx()) || egui::Popup::is_any_open(ui.ctx()) {
            return;
        }
        let n = self.rows.len();
        let page_rows = ((ui.available_height() / self.row_h()).floor() as usize).max(1);
        let cur = self.target().unwrap_or(0).min(n - 1);
        let take = |k: Key, m: Modifiers| ui.ctx().input_mut(|i| i.consume_key(m, k));
        // Shift with a key that moves picks the range.
        let range = ui.input(|i| i.modifiers.shift);
        let mut moved: Option<isize> = None;
        if take(Key::ArrowUp, Modifiers::ALT) {
            if writable && cur > 0 {
                self.move_row(cur, cur - 1, out);
            }
        } else if take(Key::ArrowDown, Modifiers::ALT) {
            if writable && cur + 1 < n {
                self.move_row(cur, cur + 1, out);
            }
        } else if take(Key::ArrowUp, Modifiers::NONE) {
            moved = Some(-1);
        } else if take(Key::ArrowDown, Modifiers::NONE) {
            moved = Some(1);
        } else if take(Key::Home, Modifiers::NONE) {
            moved = Some(-(n as isize));
        } else if take(Key::End, Modifiers::NONE) {
            moved = Some(n as isize);
        } else if take(Key::PageUp, Modifiers::NONE) {
            moved = Some(-(page_rows as isize));
        } else if take(Key::PageDown, Modifiers::NONE) {
            moved = Some(page_rows as isize);
        } else if take(Key::Enter, Modifiers::NONE) {
            if let Some(r) = self.rows.get(cur) {
                out.push(Action::Open(r.id));
            }
        } else if take(Key::F2, Modifiers::NONE) {
            if let Some(r) = self.rows.get(cur).map(|r| r.id)
                && writable
            {
                self.start_rename(r);
            }
        } else if crate::shell::keys::take_escape(ui.ctx()) {
            self.picked.clear();
            self.armed = false;
        } else if take(Key::Space, Modifiers::NONE) {
            // Space also arrives as text, which the command line takes as Enter.
            ui.ctx().input_mut(|i| i.events.retain(|e| !matches!(e, egui::Event::Text(t) if t == " ")));
            if let Some(r) = self.rows.get(cur) {
                out.push(Action::Preview(r.id));
            }
        } else if ui.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::Text(_) | egui::Event::Key { pressed: true, .. }))) {
            // Any other key goes to the command line and disarms the panel.
            self.armed = false;
        }
        if let Some(by) = moved {
            // From the cursor's page, wherever the pick was.
            if let Some(at) = self.rows.get(cur).map(|r| r.id).filter(|p| self.picked.cursor() != Some(*p)) {
                self.picked.click(at);
            }
            let pages = self.shown_pages();
            if let Some(page) = self.picked.step(&pages, by, range) {
                self.cursor = self.index_of(page);
                self.reveal = self.cursor;
            }
        }
    }
}

/// The ground of a page row: lit when `picked`, with a bar at its left when `open`.
fn ground(p: &egui::Painter, row: Rect, open: bool, picked: bool, hovered: bool) {
    if picked {
        p.rect_filled(row, 0.0, ecad_widgets::color(ecad_widgets::SHELL.accent_soft));
    } else if hovered {
        p.rect_filled(row, 0.0, crate::shell::left::colours().chrome);
    }
    if open {
        ecad_widgets::prim::picked_bar(p, row);
    }
}

/// Draw the icon of `page`'s type at the left of its row `at`. Returns where what follows it starts.
fn type_icon(p: &egui::Painter, at: Rect, page: &PageRow, ink: Color32) -> f32 {
    let r = Rect::from_center_size(pos2(at.left() + 12.0, at.center().y), egui::Vec2::splat(MARK));
    ecad_widgets::icons::paint(p, r, icon_of(page), ink);
    r.right() + 7.0
}

/// The right-click menu of `resp`. With the menu open already, a right-click elsewhere on it opens the menu again there: egui
/// alone takes that click for one outside the menu, and only closes it.
fn menu_of(resp: &egui::Response, content: impl FnOnce(&mut egui::Ui)) {
    let popup = egui::Popup::context_menu(resp);
    let popup = if resp.secondary_clicked() { popup.close_behavior(egui::PopupCloseBehavior::IgnoreClicks) } else { popup };
    popup.show(content);
}

/// The menu of the space under the pages, and of the line of a folder with no page (`folder`): a new page or folder there.
fn empty_menu(resp: &egui::Response, folder: Option<FolderId>, writable: bool, out: &mut Vec<Action>) {
    menu_of(resp, |ui| {
        if ui.add_enabled(writable, egui::Button::new(tr!("pages.project_panel.new_page"))).clicked() {
            out.push(folder.map_or(Action::New, |f| Action::NewPageIn(Some(f))));
            ui.close();
        }
        if ui.add_enabled(writable, egui::Button::new(crate::text::label(NEW_FOLDER))).clicked() {
            out.push(Action::NewFolder(folder));
            ui.close();
        }
    });
}

/// The icon of a page's type: a generated page's by what it shows, any other by its page type.
pub fn icon_of(page: &PageRow) -> Icon {
    use ecad_model::GenKind as G;
    match page.generated {
        Some(G::Cover | G::Contents) => Icon::Book,
        Some(G::Revisions) => Icon::History,
        Some(G::TerminalBlocks) => Icon::TerminalBlock,
        Some(G::PlcNodes | G::IoTest) => Icon::Plc,
        Some(G::Network) => Icon::Share,
        Some(G::Report) => Icon::Table,
        None => match &page.page_type {
            ecad_model::StyleRef::Builtin(word) => match word.as_str() {
                "schematic" => Icon::Wire,
                "front" => Icon::Book,
                "network" => Icon::Share,
                "singleline" => Icon::Power,
                "panel" => Icon::Cube,
                "report" => Icon::Table,
                _ => Icon::Text,
            },
            ecad_model::StyleRef::Own(_) => Icon::Pages,
        },
    }
}

/// A field typed over a row (`edit` holds its text and the refusal shown under it), named `label`
/// for a screen reader, with `name` as its stable id (its author id). Returns
/// `Some((text, true))` to commit (Enter or a click elsewhere, text changed), `Some((_, false))`
/// to cancel (Esc or unchanged), `None` while typing.
fn in_place<T>(ui: &mut egui::Ui, rect: Rect, name: &str, label: &str, edit: &mut InPlace<T>) -> Option<(String, bool)> {
    let id = egui::Id::unique(name);
    let refused = edit.error.is_some();
    let resp = InPlaceField::new(&mut edit.text, id, label).select(edit.old.chars().count()).refused(refused).show(ui, rect);
    ecad_widgets::prim::author_id(&resp, name);
    if let Some(e) = &edit.error {
        egui::Tooltip::always_open(ui.ctx().clone(), ui.layer_id(), id.with("error"), egui::PopupAnchor::Position(rect.left_bottom()))
            .show(|ui| ui.label(RichText::new(e).small().color(crate::shell::left::colours().error)));
    }
    if !resp.lost_focus() {
        return None;
    }
    let esc = crate::shell::keys::escape_pressed(ui.ctx());
    ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter));
    crate::shell::keys::take_escape(ui.ctx());
    InPlaceField::close(ui.ctx(), id);
    let text = edit.text.trim().to_string();
    if esc || text == edit.old {
        return Some((text, false));
    }
    Some((text, true))
}

/// `text` cut with `…` to fit `width` in `font`.
fn cut(ui: &egui::Ui, text: &str, font: &egui::FontId, width: f32) -> String {
    let fits = |s: &str| ui.fonts_mut(|f| f.layout_no_wrap(s.to_string(), font.clone(), Color32::PLACEHOLDER).size().x) <= width;
    if fits(text) {
        return text.to_string();
    }
    let chars: Vec<char> = text.chars().collect();
    let (mut lo, mut hi) = (0usize, chars.len());
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        let s: String = chars.iter().take(mid).chain(std::iter::once(&'…')).collect();
        if fits(&s) {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    chars.iter().take(lo).chain(std::iter::once(&'…')).collect()
}
