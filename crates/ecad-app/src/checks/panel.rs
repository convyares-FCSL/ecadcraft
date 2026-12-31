//! The **Checks** tab of the Project panel: open ends, loose wires,
//! false-looking connections, nets with one connection point, unconnected device points and
//! number or potential conflicts, each row with where it is and a go-to.
//!
//! The rows are a copy of [`ecad_electrical::checks::kept::Checks`], which the project builds whole off the window's thread
//! and then keeps from each transaction's ops; the copy takes in the rows that changed in a frame after the edit. Live: no
//! refresh button.
//! The rows are drawn by the one table ([`crate::checks::list`]), patched with the rows
//! that appeared or went; this tab is its host until the shell places it.

use ecad_text_macros::tr;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use ecad_electrical::checks::About;
use ecad_electrical::checks::marks::{self, Marks};
use ecad_electrical::checks::shown::{Place, Shown};
use eframe::egui::{self, RichText};
use {ecad_electrical::checks::Check, ecad_electrical::checks::Fix, ecad_electrical::checks::Kind, ecad_electrical::checks::Severity};

use ecad_model::PageId;

use crate::checks::list::{CheckKey, Only};
use crate::pages::project_panel::Action;

/// What the tab says while its first build runs on the background pool.
pub(crate) const RUNNING: &str = "Running…";
/// Accessible label of the tab.
pub const CHECKS_TAB: &str = "Checks";
/// What an empty list says.
pub(crate) const NO_PROBLEMS: &str = "No problems found.";
/// The Looks connected row's fix (`joinwires {at}`).
pub const JOIN: &str = "Join";
pub(crate) const NUMBER_THEM: &str = "Number them";
/// The out-of-date built-in symbols row's fix (`starterupdate`).
pub(crate) const UPDATE_FROM_LIBRARY: &str = "Update from library";
/// Opens Finalise numbering (the Renumber dialog), never a direct write.
pub const FINALISE: &str = "Finalise";
/// Fix buttons for location and function checks.
pub(crate) const USE_CONTEXT: &str = "Use it";
pub(crate) const SET_LOCATION: &str = "Set location";
pub(crate) const SET_FUNCTION: &str = "Set function";
pub(crate) const SHOW_IN_SETTINGS: &str = "Show in Settings";
pub const SHOW: &str = "Show";
/// A style row's fix opens Settings ▸ Standard.
pub(crate) const GO_TO_STANDARDS: &str = "Open in Settings";
/// A title block row's fixes.
pub(crate) const EDIT_BLOCK: &str = "Edit block";
pub(crate) const CLEAR_PAGE_SHEET: &str = "Clear the page's sheet";
/// Fix buttons for terminal strip checks.
pub(crate) const OFFER: &str = "Offer drawn";
pub(crate) const RENUMBER_STRIP: &str = "Renumber strip";
pub(crate) const SET_CORES: &str = "Set cores\u{2026}";
/// `connector-over`'s fix.
pub(crate) const SET_PINS: &str = "Set pins";
/// `connector-lone-pin`'s fix.
pub(crate) const PLACE_MATES: &str = "Place mates";
/// Every row's button (and Ctrl+I): the row leaves the counts and the release.
pub const IGNORE: &str = "Ignore";
/// An ignored row's button (and Ctrl+I).
pub const PUT_BACK: &str = "Put back";
/// The reason's field, while a row is being ignored.
pub const REASON: &str = "ecad.checks.ignore.reason";
/// The button that ignores the row with the reason typed.
pub const IGNORE_IT: &str = "ecad.checks.ignore.go";
/// The button that lists the whole project's checks again.
pub const WHOLE_PROJECT: &str = "ecad.checks.whole_project";
/// The key that ignores the picked row, or puts it back.
pub const IGNORE_KEY: egui::KeyboardShortcut = egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::I);
pub(crate) const NEXT_FREE_CORE: &str = "Next free core";
/// An open core's two fixes.
pub(crate) const MARK_SPARE: &str = "Mark spare";
pub const GO_TO_OPEN_END: &str = "Go to the open end";
pub const REMOVE: &str = "Remove";
/// Start Move Mirror Table for a table over the title block.
pub(crate) const MOVE_TABLE: &str = "Move table…";
/// Make an additional main symbol its device's main symbol.
pub(crate) const MAKE_MAIN_SYMBOL: &str = "Make main symbol";
/// Open a page's number field (a continuation sheet took its number).
pub(crate) const RENUMBER_PAGE: &str = "Renumber…";
pub(crate) const SPLIT_JUMPER_BAR: &str = "Split jumper bar";
pub(crate) const REMOVE_PARTITION: &str = "Remove partition";
pub(crate) const DROP_MISSING: &str = "Drop missing";
pub(crate) const DELETE_JUMPER_BAR: &str = "Delete jumper bar";
/// Fix buttons for multi-level terminal block checks.
pub(crate) const MOVE_NEXT_FREE: &str = "Move to next free";
pub(crate) const MOVE_NEW_POSITION: &str = "Move to new position";
pub(crate) const DROP_MISSING_LEVELS: &str = "Drop missing levels";
/// Fix button for two supplier part numbers of one part.
pub(crate) const USE_FOR_ALL: &str = "Use for all";
/// Fix button for a part listed twice; the other says the quantity it makes.
pub(crate) const REMOVE_REPEAT: &str = "Remove the repeat";
/// A protective device's poles as its row names them, or with its two sides exchanged.
pub const MARK_POLES: &str = "Yes, mark them";
pub(crate) const MARK_POLES_REVERSED: &str = "Other way round";
pub(crate) const PLACE_THEM: &str = "Place them";
pub(crate) const MAKE_STRIP_POSITION: &str = "Make strip position";
/// The PLC rows' buttons.
pub(crate) const MOVE_TO_FREE_SLOT: &str = "Move to free slot";
pub(crate) const PUT_IN_NODE: &str = "Put in node…";
pub(crate) const TAKE_OUT_OF_NODE: &str = "Take out of node";
pub(crate) const RAISE_SLOTS: &str = "Raise slots";
pub(crate) const MOVE_TO_FREE_CHANNEL: &str = "Move to free channel";
pub(crate) const RAISE_CHANNELS: &str = "Raise channels";
pub(crate) const MOVE_AFTER_OTHERS: &str = "Move after the others";
pub(crate) const UNPIN: &str = "Unpin";
pub(crate) const CLEAR_TYPED_ADDRESS: &str = "Clear the typed address";
pub(crate) const SET_ADDRESS_STYLE: &str = "Set address style";
pub(crate) const GO_TO_ITS_CELL: &str = "Go to its cell";

/// The buttons of a PLC row's fix, in the order of the commands that carry them out
/// ([`ecad_electrical::reports::accessory_fix_commands`]).
pub(crate) fn plc_buttons(f: ecad_electrical::plc::PlcFix) -> Vec<&'static str> {
    use ecad_electrical::plc::PlcFix as P;
    match f {
        P::NextFreeSlot => vec![crate::text::label(MOVE_TO_FREE_SLOT)],
        P::NodeMissing => vec![crate::text::label(PUT_IN_NODE), crate::text::label(TAKE_OUT_OF_NODE)],
        P::SlotRange { raise, free } => {
            let both = [(raise, crate::text::label(RAISE_SLOTS)), (free, crate::text::label(MOVE_TO_FREE_SLOT))];
            both.into_iter().filter_map(|(offered, words)| offered.then_some(words)).collect()
        }
        P::NoNode => vec![crate::text::label(PUT_IN_NODE)],
        P::ChannelTwice(_) => vec![crate::text::label(MOVE_TO_FREE_CHANNEL)],
        P::ChannelOver(_) => vec![crate::text::label(RAISE_CHANNELS)],
        P::Overlap { .. } => vec![crate::text::label(MOVE_AFTER_OTHERS), crate::text::label(UNPIN)],
        P::Unpin => vec![crate::text::label(UNPIN)],
        P::ClearTyped(_) => vec![crate::text::label(CLEAR_TYPED_ADDRESS)],
        P::NoAddress => vec![crate::text::label(SET_ADDRESS_STYLE)],
        P::Rename(_) => vec![crate::text::label(GO_TO_ITS_CELL)],
    }
}

/// The two buttons of a fix that has two.
pub fn pair(f: Fix) -> Option<[&'static str; 2]> {
    match f {
        Fix::JumperBarAcrossPartition(..) => Some([crate::text::label(SPLIT_JUMPER_BAR), crate::text::label(REMOVE_PARTITION)]),
        Fix::JumperBarOrphan(..) => Some([crate::text::label(DROP_MISSING), crate::text::label(DELETE_JUMPER_BAR)]),
        Fix::LevelMissing(..) => Some([crate::text::label(DROP_MISSING_LEVELS), crate::text::label(DELETE_JUMPER_BAR)]),
        Fix::MarkPoles(_) => Some([crate::text::label(MARK_POLES), crate::text::label(MARK_POLES_REVERSED)]),
        Fix::CoreOpen(..) => Some([crate::text::label(MARK_SPARE), crate::text::label(GO_TO_OPEN_END)]),
        Fix::AssignCable(_) | Fix::UseDrawing(..) => crate::cables::manager::pair(f),
        Fix::Plc(_, f) => <[&str; 2]>::try_from(plc_buttons(f)).ok(),
        _ => None,
    }
}

/// Page `page` as the list says it: its number and title.
pub(crate) fn page_name(doc: &ecad_model::Document, page: PageId) -> String {
    let number = ecad_electrical::references::cables::page_number(doc, page);
    let title = doc.pages().get(&page).map(|p| p.title.to_string()).unwrap_or_default();
    if title.is_empty() { number } else { format!("{number} {title}") }
}

/// One copied row, ready to draw.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub check: Check,
    /// `/2.1`.
    pub locator: String,
    /// It is ignored, and why (empty: no reason given).
    pub ignored: Option<String>,
}

/// A row being ignored: the reason is asked over the table.
#[derive(Debug, Clone, PartialEq)]
struct Asking {
    row: Row,
    reason: String,
    /// The field takes the keyboard on its first frame.
    focus: bool,
}

/// The accessible label of a row: `Warning: Open end, /3.2, -W01 3`.
pub fn row_label(r: &Row) -> String {
    let sev = match r.check.severity() {
        Severity::Error => tr!("checks.list.error"),
        Severity::Warning => tr!("checks.list.warning"),
        Severity::Note => tr!("checks.list.note"),
    };
    // A check whose words are a sentence of its own (`what` holds `which`) says it once, without its full stop.
    let what = crate::checks::what(&r.check);
    let what = what.trim_end_matches('.');
    let which = crate::checks::which(&r.check);
    let which = which.trim_end_matches('.');
    let mut parts = vec![what];
    if !r.locator.is_empty() {
        parts.push(&r.locator);
    }
    if !which.is_empty() && !what.contains(which) {
        parts.push(which);
    }
    format!("{sev}: {}", parts.join(", "))
}

/// The reason field's width.
const REASON_WIDTH: f32 = 320.0;

/// `ignorecheck` of row `r`.
fn run_ignore(r: &Row, reason: Option<String>, back: bool) -> Option<Action> {
    use ecad_electrical::checks::commands::{Ignorecheck, IgnorecheckParams};
    let p = IgnorecheckParams { finding: r.check.finding(), reason, back: back.then_some(true) };
    ecad_engine::commands::line::<Ignorecheck>(&p).ok().map(Action::RunLine)
}

/// The check a step goes to.
#[derive(Debug)]
pub(crate) struct Step {
    pub check: Check,
    /// Its place among the checks stepped through, from 1, and how many they are.
    pub n: usize,
    pub count: usize,
    /// Its row in words ([`row_label`]).
    pub words: String,
}

/// The tab's state.
#[derive(Debug)]
pub struct ChecksPanel {
    /// (project serial, change count, filter, the language shown) the copy was taken at: a row is known by its words, so a
    /// new language copies it again.
    seen: Option<(u64, u64, BTreeSet<Kind>, &'static str)>,
    /// The project the notes were opened in: another one starts with them closed.
    opened_in: Option<u64>,
    /// What the table does not show yet: it is brought up to date when it is drawn.
    unshown: Option<ecad_widgets::table::Changed<CheckKey>>,
    /// Kinds unticked in Show (kept for the session).
    pub hidden: BTreeSet<Kind>,
    /// The one page whose checks are listed, and its name.
    page: Option<(PageId, String)>,
    /// What a list's row is, whose checks alone are listed, and its name.
    about: Option<(marks::Row, String)>,
    /// What of the project and of the rows those listed for `about` are of.
    about_read: Option<(u64, u64)>,
    /// Which checks each object has, for the lists' marks, and the project it is of.
    marks: (Option<u64>, Marks),
    /// The row gone to last (highlighted).
    pub selected: Option<usize>,
    /// The check gone to last, and its place among those [`ChecksPanel::step`] goes through. Its place is where the next
    /// step goes on when the check itself is gone.
    at: Option<(CheckKey, usize)>,
    /// After a click in the list, ↑/↓ move between rows and Enter goes to.
    pub armed: bool,
    /// Counts of the shown rows: errors, warnings.
    counts: (usize, usize),
    /// How many times the copy was taken (tests: only when the list changed).
    pub copies: u64,
    /// Rows laid out on the last frame (tests: virtualised).
    pub rows_drawn: usize,
    /// The project cannot be written: no fix buttons.
    pub read_only: bool,
    /// The first build of the Checks list is still running: the tab says so instead of the rows.
    pub building: bool,
    /// The list was drawn in the last frame.
    pub(crate) on_screen: bool,
    /// The rows as a table source, and the table.
    pub source: crate::checks::list::ChecksSource,
    pub table: ecad_widgets::table::Table<CheckKey>,
    /// What the last copy did to the table (tests).
    pub last_change: Option<ecad_widgets::table::Changed<CheckKey>>,
    asking: Option<Asking>,
    /// How many times the project's rows changed: what was read from them is of that number.
    changed: u64,
    /// What was found on what the panels show, and the project's serial, its change count and `changed` it is of.
    found: ((u64, u64, u64), BTreeMap<Vec<About>, Arc<Vec<Row>>>),
}

/// How many answers of [`ChecksPanel::on`] are kept: more than the panels on the screen at once.
const FOUND_KEPT: usize = 16;

impl Default for ChecksPanel {
    fn default() -> Self {
        let mut table = ecad_widgets::table::Table::new("ecad.checks", tr!("cables.list.checks"));
        table.empty = crate::text::label(NO_PROBLEMS);
        Self {
            seen: None,
            opened_in: None,
            unshown: None,
            hidden: BTreeSet::new(),
            page: None,
            about: None,
            about_read: None,
            marks: Default::default(),
            selected: None,
            at: None,
            armed: false,
            counts: (0, 0),
            copies: 0,
            rows_drawn: 0,
            read_only: false,
            building: false,
            on_screen: false,
            source: Default::default(),
            table,
            last_change: None,
            asking: None,
            changed: 0,
            found: Default::default(),
        }
    }
}

impl ChecksPanel {
    /// The open rows shown now.
    pub fn rows(&self) -> &[Row] {
        self.source.open_rows()
    }

    /// The project's open rows about `of`, in book order, the worst first; read again only after a change.
    pub(crate) fn on(&mut self, serial: u64, p: &ecad_engine::Project, of: &[About]) -> crate::checks::Found {
        let Some(kept) = p.kept_checks() else { return crate::checks::Found { reading: true, ..Default::default() } };
        let key = (serial, p.change_count(), self.changed);
        if self.found.0 != key || self.found.1.len() >= FOUND_KEPT {
            self.found = (key, BTreeMap::new());
        }
        let doc = p.ledger.document();
        let off = self.marks.1.off(doc, &of.iter().map(|a| Place::from(*a)).collect::<Vec<_>>());
        if let Some(rows) = self.found.1.get(of) {
            return crate::checks::Found { rows: rows.clone(), off, ..Default::default() };
        }
        let shown = Shown::new(doc, of.iter().copied());
        let checks = ecad_electrical::checks::sort(doc, kept.rows().filter(|c| shown.has(doc, c)).cloned().collect());
        let mut places = ecad_model::naming::numbering::Places::new(doc);
        let rows = checks.into_iter().map(|check| Row { locator: check.locator(&mut places), check, ignored: None });
        let rows = Arc::new(rows.collect::<Vec<_>>());
        self.found.1.insert(of.to_vec(), rows.clone());
        crate::checks::Found { rows, off, ..Default::default() }
    }

    /// The page whose checks alone are listed.
    pub fn page(&self) -> Option<PageId> {
        self.page.as_ref().map(|p| p.0)
    }

    /// List the checks of one page, given with its name, or of the whole project.
    pub(crate) fn set_page(&mut self, page: Option<(PageId, String)>) {
        if self.page() != page.as_ref().map(|p| p.0) || self.about.take().is_some() {
            self.source.list_only(page.as_ref().map(|p| Only::Page(p.0)));
            self.unshown = Some(ecad_widgets::table::Changed::All);
        }
        self.page = page;
    }

    /// List the checks about what a list's row is, `about`, called `name`.
    pub(crate) fn list_about(&mut self, about: marks::Row, name: String) {
        self.page = None;
        self.about = Some((about, name));
        self.about_read = None;
    }

    /// What the checks listed are about, when they are those of a list's row.
    pub fn about(&self) -> Option<&[Place]> {
        self.about.as_ref().map(|(a, _)| a.as_slice())
    }

    /// Find the rows about what is listed again, after a change of the project or of the rows.
    fn read_about(&mut self, count: u64, doc: &ecad_model::Document) {
        let Some((about, _)) = &self.about else { return };
        let now = Some((count, self.changed));
        if self.about_read == now {
            return;
        }
        self.about_read = now;
        let shown = Shown::new(doc, about.iter().copied());
        let rows = self.source.rows().iter().zip(self.source.all_keys());
        let only = Only::Rows(rows.filter(|(r, _)| shown.has(doc, &r.check)).map(|(_, k)| *k).collect());
        if self.source.only() != Some(&only) {
            self.source.list_only(Some(only));
            self.unshown = Some(ecad_widgets::table::Changed::All);
        }
    }

    /// Which checks each object of project `serial` has; `None` while they are read.
    pub(crate) fn marks(&self, serial: u64) -> Option<&Marks> {
        (self.marks.0 == Some(serial)).then_some(&self.marks.1)
    }

    /// The project ([`crate::shell::app::Seen`]) the rows are of; `None` until its checks have been made.
    pub(crate) fn made_for(&self) -> Option<u64> {
        self.seen.as_ref().map(|s| s.0).filter(|_| !self.building)
    }

    /// Errors and warnings among the rows shown (the shell's Checks pill).
    pub fn counts(&self) -> (usize, usize) {
        self.counts
    }

    /// The title of the tab: `Checks (5)`.
    pub fn title(&self) -> String {
        let open = self.rows().len();
        if open == 0 {
            crate::text::label(CHECKS_TAB).to_string()
        } else {
            tr!("checks.panel.tab_count", tab = crate::text::label(CHECKS_TAB).to_string(), count = open.to_string())
        }
    }

    /// Forget the copy: the next [`ChecksPanel::sync`] takes it again and the table is built
    /// whole (shown again).
    pub fn invalidate(&mut self) {
        self.seen = None;
        self.table.reset();
    }

    /// Bring the copy up to date with the project's kept list, as it was last caught up with
    /// ([`ecad_engine::Project::catch_up`]): the rows that changed, or all of them when the copy is not of this list.
    pub fn sync(&mut self, serial: u64, p: &mut ecad_engine::Project) {
        let language = crate::text::current();
        if p.kept_checks().is_none() {
            return;
        }
        if self.opened_in.replace(serial).is_some_and(|s| s != serial) {
            self.table.view.close_own();
        }
        let same_view = self.seen.as_ref().is_some_and(|(s, _, h, l)| *s == serial && *h == self.hidden && *l == language);
        let count = p.change_count();
        let followed = p.follow_checks();
        if let Some(kept) = p.kept_checks() {
            let reached = followed.as_ref().filter(|_| self.marks.0 == Some(serial)).map(|f| &f.reached);
            self.marks.1.follow(p.ledger.document(), kept, reached);
            self.marks.0 = Some(serial);
        }
        let followed = followed.filter(|_| same_view);
        let since = self.seen.as_ref().map_or(0, |s| s.1);
        if let Some(f) = &followed
            && since == count
            && f.before.is_empty()
            && f.now.is_empty()
        {
            self.read_about(count, p.ledger.document());
            return;
        }
        self.changed += 1;
        let p: &ecad_engine::Project = p;
        let doc = p.ledger.document();
        // The page listed may have another number or title now, or be gone.
        let page = self.page().filter(|id| doc.pages().contains_key(id));
        self.set_page(page.map(|id| (id, page_name(doc, id))));
        let mut places = ecad_model::naming::numbering::Places::new(doc);
        let mut row = |(check, ignored): ecad_electrical::checks::kept::Shown| Row { locator: check.locator(&mut places), check, ignored };
        let shown = |(c, _): &ecad_electrical::checks::kept::Shown| !self.hidden.contains(&c.kind);
        let order = ecad_electrical::checks::book_order(doc);
        // The pages' places in the book as they were, and only so many pages changed: the rows are where they were.
        let pages = p.changes_since(since).filter(|_| p.device_changes_since(since).is_some_and(|t| !t.pages));
        let patched = followed.zip(pages).and_then(|(f, pages)| {
            let went: Vec<Row> = f.before.into_iter().filter(&shown).map(|(check, ignored)| Row { check, locator: String::new(), ignored }).collect();
            let came: Vec<Row> = f.now.into_iter().filter(&shown).map(&mut row).collect();
            let mut places = ecad_model::naming::numbering::Places::new(doc);
            self.source.patch(&order, &went, came, &pages, |c| c.locator(&mut places))
        });
        let changed = match patched {
            Some(changed) => changed,
            None => {
                let mut rows: Vec<Row> = p.kept_checks().into_iter().flat_map(|c| c.all_shown()).filter(&shown).map(&mut row).collect();
                rows.sort_by_cached_key(|r| (r.ignored.is_some(), r.check.order_key(&order)));
                self.source.set(rows);
                ecad_widgets::table::Changed::All
            }
        };
        self.seen = Some((serial, count, self.hidden.clone(), language));
        self.read_about(count, doc);
        if changed == ecad_widgets::table::Changed::Nothing {
            return;
        }
        let of = |s: Severity| self.source.open_rows().iter().filter(|r| r.check.severity() == s).count();
        self.counts = (of(Severity::Error), of(Severity::Warning));
        self.unshown = Some(match (self.unshown.take(), changed.clone()) {
            (Some(ecad_widgets::table::Changed::Keys(mut a)), ecad_widgets::table::Changed::Keys(b)) => {
                a.extend(b);
                ecad_widgets::table::Changed::Keys(a)
            }
            (Some(ecad_widgets::table::Changed::All), _) => ecad_widgets::table::Changed::All,
            (_, now) => now,
        });
        self.last_change = Some(changed);
        if self.selected.is_some_and(|i| i >= self.source.open_rows().len()) {
            self.selected = None;
        }
        self.copies += 1;
    }

    /// Ask the reason to ignore row `r`, or put it back: what its button and Ctrl+I do.
    fn ignore(&mut self, r: Row) -> Option<Action> {
        if r.ignored.is_none() {
            self.asking = Some(Asking { row: r, reason: String::new(), focus: true });
            return None;
        }
        run_ignore(&r, None, true)
    }

    /// The line over the table that asks why a row is ignored; Enter or Ignore ignores it, Esc or Cancel does not.
    fn ask(&mut self, ui: &mut egui::Ui) -> Option<Action> {
        let mut asking = self.asking.take()?;
        let (mut go, mut close) = (false, false);
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(tr!("checks.panel.ignore_this", row = crate::checks::line(&asking.row.check))).strong());
            let r = ecad_widgets::control::TextEntry::new(&mut asking.reason, tr!("checks.list.reason"))
                .placeholder(tr!("checks.panel.reason_if_wanted"))
                .char_limit(ecad_model::objects::checks::MAX_REASON)
                .author_id(REASON)
                .width(REASON_WIDTH)
                .show(ui);
            if asking.focus {
                r.request_focus();
                asking.focus = false;
            }
            let (enter, esc) = ui.input(|i| (i.key_pressed(egui::Key::Enter), i.key_pressed(egui::Key::Escape)));
            go = r.lost_focus() && enter;
            close = esc;
            let b = ui.add(ecad_widgets::prim::Button::new(crate::text::label(IGNORE)).kind(ecad_widgets::prim::Kind::Primary).small());
            ecad_widgets::prim::author_id(&b, IGNORE_IT);
            go |= b.clicked();
            close |= ui.add(ecad_widgets::prim::Button::new(tr!("agent.undo_session.cancel")).small()).clicked();
        });
        if go || close {
            // The keyboard goes back to the rows, without the Enter that ended this: there it opens a row.
            ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter));
            ui.memory_mut(|m| m.request_focus(self.table.id()));
        }
        if go {
            return run_ignore(&asking.row, Some(asking.reason.trim().to_string()).filter(|r| !r.is_empty()), false);
        }
        if !close {
            self.asking = Some(asking);
        }
        None
    }

    /// Button `k` of row `r`'s fix `f`, as an action.
    pub(crate) fn fix(r: &Row, f: Fix, k: usize) -> Option<Action> {
        // An open core's Mark spare / Go to the open end.
        if let Fix::CoreOpen(..) = f {
            return Some(Action::CoreFix(f, k));
        }
        // The cable manager's rows.
        if let Fix::AssignCable(_) | Fix::UseDrawing(..) | Fix::ShowCableField(..) = f {
            return Some(Action::CableFix(f, k));
        }
        if let Fix::Plc(c, ecad_electrical::plc::PlcFix::Rename(i)) = f {
            return Some(Action::EditPlcVariable(c, i));
        }
        if pair(f).is_some() {
            return Some(Action::AccessoryFix(f, k));
        }
        Some(match (f, r.check.page) {
            (Fix::Join(at), Some(page)) => Action::JoinWires(page, at),
            (Fix::NumberThem, _) => Action::NumberThem,
            (Fix::UpdateStarters, _) => Action::UpdateStarters,
            (Fix::Finalise, _) => Action::Finalise,
            (Fix::UseContext(c, a), _) => Action::UseContext(c, a),
            (Fix::SetDesignation(c, _), _) => Action::GoToDevice(c),
            (Fix::ChoosePart(ecad_electrical::reports::Owner::Device(c)), _) => Action::ChoosePart(c),
            // An enclosure or panel item: its panel page, with it selected (the inspector shows its part).
            (Fix::ChoosePart(_), _) => Action::OpenCheck(Box::new(r.check.clone())),
            (Fix::ShowDesignations, _) => Action::ShowDesignations,
            (Fix::ShowReports, _) => Action::ShowReports,
            (Fix::OfferDrawn(c), _) => Action::OfferDrawn(c),
            (Fix::RenumberStrip(c), _) => Action::RenumberStrip(c),
            (Fix::SetCores(k), _) => Action::SetCores(k),
            (Fix::NextFreeCore(w), _) => Action::NextFreeCore(w),
            (Fix::ShowCables, _) => Action::ShowCables,
            (Fix::OpenStandards(w), _) => Action::OpenStandards(w),
            // Cable rating and cable type fixes.
            (
                Fix::ShowRating(_)
                | Fix::UseSize(..)
                | Fix::PickCableType(..)
                | Fix::SetBasis(..)
                | Fix::ClearProtectedBy(_)
                | Fix::ChooseRatingTable
                | Fix::ShowRatedWires
                | Fix::CoreOpen(..),
                _,
            ) => Action::RatingFix(f),
            (
                Fix::MoveToNextFree(_)
                | Fix::MoveToNewPosition(_)
                | Fix::FuseDevices
                | Fix::Plc(..)
                | Fix::ConnectorNextPin(_)
                | Fix::SetPins(..)
                | Fix::MarkPoles(_)
                | Fix::JumperBarAcrossPartition(..)
                | Fix::JumperBarOrphan(..)
                | Fix::PlaceByRule(_)
                | Fix::LevelMissing(..)
                | Fix::UseArticle(..)
                | Fix::DropMissingFor(..),
                _,
            ) => Action::AccessoryFix(f, 0),
            (Fix::PartTwice(..), _) => Action::AccessoryFix(f, k),
            (Fix::PlaceMates(c, side), _) => Action::PlaceMates(c, side),
            (Fix::MoveTable(_), _) => Action::MoveTable(Box::new(r.check.clone())),
            (Fix::MainSymbol(rep), _) => Action::RunLine(format!("mainsymbol {{\"representation\": \"{}\"}}", rep.hex())),
            (Fix::MarkBond(t), _) => Action::RunLine(format!("wiresettings {{\"neutral_earth_bond\": \"{}\"}}", t.hex())),
            (Fix::RenumberPage(page), _) => Action::RenumberPage(page),
            // Use its usual type, Reset, Remove.
            (Fix::Page(f), _) => Action::RunLine(f.line()),
            // Close up, Use W × D, Use 1:n, Move to this panel, Remove from panel, Delete.
            (Fix::Panel(f), _) => Action::RunLine(f.line(k)?),
            (Fix::EditTitleBlock(page, item), _) => Action::EditTitleBlock(page, item),
            (Fix::ClearPageSheet(page), _) => Action::ClearPageSheet(page),
            (Fix::Join(_), None) => return None,
            (Fix::AssignCable(_) | Fix::UseDrawing(..) | Fix::ShowCableField(..), _) => Action::CableFix(f, k),
            (Fix::ShowPower(c), _) => Action::ShowPower(c),
            (Fix::ShowHeat(e) | Fix::ChooseHeatTransfer(e), _) => Action::ShowHeat(e),
            (Fix::UpdateFrom3d(e), _) => Action::UpdateFrom3d(e),
            (Fix::OpenPowerStandards, _) => Action::OpenStandards(ecad_model::StyleCatalogue::HeatTransfer),
            (Fix::OpenPotentials, _) => Action::OpenPotentials,
        })
    }

    /// Pick row `key` and give its check.
    fn pick(&mut self, key: CheckKey) -> Option<Box<ecad_electrical::checks::Check>> {
        self.at = self.stops().iter().position(|k| *k == key).map(|i| (key, i));
        let r = self.source.row(key)?;
        self.selected = self.source.place(key).filter(|i| *i < self.source.open_rows().len());
        Some(Box::new(r.check.clone()))
    }

    /// Whether there is a check to step to.
    pub(crate) fn can_step(&self) -> bool {
        !self.building && self.rows().iter().any(|r| r.check.page.is_some())
    }

    /// The checks a step goes through: the open rows with a place on a page, in the order the table lists them, those of a
    /// closed row of notes too. All of them in book order when what the table shows has none.
    fn stops(&self) -> Vec<CheckKey> {
        let stop = |k: &CheckKey| self.source.row(*k).is_some_and(|r| r.ignored.is_none() && r.check.page.is_some());
        let shown: Vec<CheckKey> = self.table.view.listed_keys().into_iter().filter(stop).collect();
        if shown.is_empty() { self.source.all_keys().iter().copied().filter(stop).collect() } else { shown }
    }

    /// The table takes in the rows that changed.
    fn follow(&mut self) {
        if let Some(changed) = self.unshown.take() {
            self.table.update(&self.source, changed);
        }
    }

    /// Pick the check after the one gone to last (`forward`), or the one before; the first or the last when none was, and
    /// round from one end to the other.
    pub(crate) fn step(&mut self, forward: bool) -> Option<Step> {
        self.follow();
        let stops = self.stops();
        let count = stops.len();
        let last = count.checked_sub(1)?;
        let now = self.at.map(|(key, place)| stops.iter().position(|k| *k == key).ok_or(place));
        let i = match (now, forward) {
            (None, true) => 0,
            (None, false) => last,
            (Some(Ok(i)), true) => (i + 1) % count,
            // Its place is the next one's now.
            (Some(Err(i)), true) => i % count,
            (Some(Ok(i) | Err(i)), false) => i.min(count).checked_sub(1).unwrap_or(last),
        };
        let key = *stops.get(i)?;
        self.at = Some((key, i));
        self.selected = self.source.place(key);
        self.table.view.open_own(&self.source, &[key]);
        self.table.reveal(&[key]);
        let r = self.source.row(key)?;
        Some(Step { check: r.check.clone(), n: i + 1, count, words: row_label(r) })
    }

    /// The tab's contents: the Show filter and counts, then the table. Returns the actions asked
    /// for.
    pub fn show(&mut self, ui: &mut egui::Ui, writable: bool) -> Vec<Action> {
        use ecad_widgets::table::TableEvent;
        let mut out = Vec::new();
        self.on_screen = true;
        if self.building {
            ecad_widgets::prim::note(ui, crate::text::label(RUNNING), ecad_widgets::prim::Tone::Neutral);
            return out;
        }
        let dim = ecad_widgets::color(ecad_widgets::SHELL.text_2);
        let mut whole = false;
        ui.horizontal(|ui| {
            let label = if self.hidden.is_empty() { tr!("checks.panel.all_kinds") } else { tr!("checks.panel.some_kinds") };
            ui.label(RichText::new(tr!("checks.panel.show")).small());
            ui.menu_button(RichText::new(format!("{label} \u{25be}")).small(), |ui| {
                for k in Kind::ALL {
                    let mut on = !self.hidden.contains(&k);
                    if ecad_widgets::prim::Checkbox::new(&mut on, &crate::checks::kind_words(k)).show(ui).changed() {
                        if on {
                            self.hidden.remove(&k);
                        } else {
                            self.hidden.insert(k);
                        }
                    }
                }
            });
            let (e, w) = self.counts;
            ui.label(RichText::new(crate::inspector::check_card::count_words(e, w)).small().color(dim));
            if let Some(name) = self.page.as_ref().map(|(_, name)| name).or(self.about.as_ref().map(|(_, name)| name)) {
                ui.label(RichText::new(tr!("checks.panel.only_page", page = name)).small().strong());
                let r = ui.add(ecad_widgets::prim::Button::new(tr!("reports.labels.whole_project")).small());
                ecad_widgets::prim::author_id(&r, WHOLE_PROJECT);
                whole = r.clicked();
            }
        });
        if whole {
            self.set_page(None);
        }
        self.follow();
        let fixes = writable && !self.read_only;
        if self.source.fixes != fixes {
            self.source.fixes = fixes;
            self.table.update(&self.source, ecad_widgets::table::Changed::All);
        }
        out.extend(self.ask(ui));
        // Ctrl+I on the picked row, while the table has the keyboard.
        let id = self.table.id();
        if fixes
            && ui.memory(|m| m.has_focus(id))
            && ui.input_mut(|i| i.consume_shortcut(&IGNORE_KEY))
            && let Some(r) = self.table.selection.cursor().and_then(|k| self.source.row(k)).cloned()
        {
            out.extend(self.ignore(r));
        }
        if self.source.show_ignored(self.table.view.chip_on(crate::checks::list::IGNORED_CHIP)) {
            self.table.update(&self.source, ecad_widgets::table::Changed::All);
        }
        let events = self.table.show(ui, &self.source);
        self.rows_drawn = self.table.rows_drawn;
        // The row's menu has the one item.
        if let Some((key, _)) = self.table.take_menu() {
            out.extend(self.source.row(key).map(|r| Action::HelpOn(r.check.kind)));
        }
        for e in events {
            match e {
                // One row clicked (or reached with the arrows): its place is shown on the page, the list stays.
                TableEvent::Selected(keys) if keys.len() == 1 => {
                    if let Some(k) = keys.first() {
                        self.armed = true;
                        out.extend(self.pick(*k).map(Action::GotoCheck));
                    }
                }
                TableEvent::GoTo { key, .. } | TableEvent::Open(key) => {
                    out.extend(self.pick(key).map(Action::OpenCheck));
                }
                TableEvent::Button { key, col: crate::checks::list::IGNORE, .. } => {
                    if let Some(r) = self.source.row(key).cloned() {
                        out.extend(self.ignore(r));
                    }
                }
                TableEvent::Button { key, col: crate::checks::list::HELP, .. } => {
                    out.extend(self.source.row(key).map(|r| Action::HelpOn(r.check.kind)));
                }
                TableEvent::Button { key, index: k, .. } => {
                    if let Some(r) = self.source.row(key)
                        && let Some(f) = r.check.fix
                    {
                        out.extend(Self::fix(r, f, k));
                    }
                }
                TableEvent::Export(what) => crate::workspace::export(ui, what),
                TableEvent::Selected(_) | TableEvent::Commit { .. } => {}
            }
        }
        out
    }
}
