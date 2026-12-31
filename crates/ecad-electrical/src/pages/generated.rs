//! Generated pages: a page whose content ECAD draws from the project
//! (cover, contents, revision list, the reports; the terminal plan and the
//! cable schedule). It is a page like any other for numbers,
//! folders and the book; its kind is [`ecad_model::Page::kind`], set only when it
//! is made. Nothing drawn on it is stored.
//!
//! # Semantics
//! - A generated page has one or more **sheets**: a table that does not fit continues on the next
//!   sheet of the same page, header repeated, and each marked at its top right with which it is (`Sheet 2 of 3`) ([`rows_per_sheet`]: as many rows as the page's frame leaves room for). The sheets
//!   are views of the one stored page, never stored themselves. The page window shows one sheet
//!   at a time, at the origin, and draws only that one; Print Book and PDF lay every sheet side
//!   by side, sheet *i* at x = *i* × (paper width + [`SHEET_GAP`]), and cut them apart. A point in
//!   that side-by-side layout (a go-to into a later sheet) is on sheet [`sheet_at`].
//! - Each sheet is a page of the book: the page's frame and title block, the page's title (no sheet count), its own
//!   number, Next the following sheet's on all but the last sheet, and Total counting the pages of the whole book.
//! - Content lies on the reserved, locked layer [`LAYER`]; it is mapped like the frame, so
//!   selecting it selects nothing and editing it is refused.
//!
//! # When it is worked out
//! An edit never works a generated page out. The one shown catches up in a later frame, and every one is up to date when it
//! is opened, printed or released; between those moments its sheet count, and so the numbers of the pages after it, stay
//! as they were last worked out ([`crate::views::Views::last_reports`]).

use crate::checks::{About, Fill, Sentence};
use crate::language::{Language, Prints};
use ecad_model::objects::devices::GapItem;
use std::collections::BTreeSet;

use ecad_model::document::book::{self, Book};
use ecad_model::document::sheet::unit_scale;
use ecad_model::naming::web::WebAddress;
use ecad_model::{DeviceId, Document, Op, PageId, Pt};

use crate::locations::designations::Aspect;
use crate::reports::kept::ReportModels;
use crate::terminal_strips::accessories::Acc;
use crate::terminal_strips::strip_model::{bridge, on_clamp};

/// The reserved layer of generated content (`ecad.generated`), locked.
pub const LAYER: &str = "ECAD-GENERATED";
/// Gap between the sheets of one page, in millimetres.
pub const SHEET_GAP: f64 = 50.0;
/// The column widths are for an A3 drawing area this wide.
pub const A3_AREA: f64 = 390.0;

/// `ecad.table-row`: a report table's row height in `doc`, millimetres.
pub fn row_mm(doc: &Document) -> f64 {
    ecad_model::registry::resolve(doc, &crate::defaults::pages::TABLE_ROW, ecad_model::registry::Scope::project()).number()
}

/// `ecad.table-header`: a report table's header height in `doc`, millimetres.
pub fn header_mm(doc: &Document) -> f64 {
    ecad_model::registry::resolve(doc, &crate::defaults::pages::TABLE_HEADER, ecad_model::registry::Scope::project()).number()
}

/// Rows a sheet of `page` holds under a report table's header: as many as fit in its drawing area ([`area`]),
/// between its frame's top and its title block, so a taller block moves rows to the next sheet. At least 2.
pub fn rows_per_sheet(doc: &Document, page: PageId) -> usize {
    use ecad_model::document::sheet;
    let m = sheet::margins_of(doc, page);
    let top = f64::from(sheet::sheet_of(doc, page).height) - m.top - 5.0;
    let bottom = m.bottom + sheet::keep_out(doc, page) + 5.0;
    let n = ((top - bottom - header_mm(doc)) / row_mm(doc)).floor();
    // A sheet holds a few hundred rows at most: the cap keeps a hostile sheet size from a huge count.
    if n.is_finite() && n >= 2.0 { (n as usize).min(MAX_ROWS) } else { 2 }
}

/// Most rows one sheet holds.
const MAX_ROWS: usize = 2000;
/// `ecad.flagged` (`ecad.check-warning`, ACI 2): `?` values on screen.
pub const FLAGGED_ACI: u8 = 2;
/// `ecad.flagged-print` (ACI 7): a missing value's `?` and box when printed.
pub const FLAGGED_PRINT_ACI: u8 = 7;
/// The text of a missing value.
pub const MISSING: &str = "?";
/// Refusal of `pageprops` changing the kind.
pub const KIND_FIXED: &str = "A page's kind is set when it is made; add a new page instead.";

use ecad_model::GenKind;

/// The kind of `page`, if it is generated.
pub fn kind_of(doc: &Document, page: PageId) -> Option<GenKind> {
    doc.pages().get(&page).and_then(|p| p.kind.generated_kind())
}

/// The sheet of a report that is no page of `doc`, with `page` as the page it is like: A4 upright, and Letter upright for a project on US paper or in
/// inches.
pub fn upright_sheet(doc: &Document, page: PageId) -> ecad_model::document::sheet::SheetSpec {
    use ecad_model::document::sheet::{SheetSpec, sheet_of};
    let spec = sheet_of(doc, page);
    let is_us = spec.preset_name().is_some_and(|name| ["Letter", "Legal", "Tabloid", "ANSI"].iter().any(|us| name.starts_with(us)));
    let name = if is_us || doc.settings().length_unit == ecad_model::LengthUnit::Inch { "Letter portrait" } else { "A4 portrait" };
    SheetSpec::preset(name).unwrap_or(spec)
}

/// The first page of `doc` that is drawn from its data and is no cover: what a page like its report pages takes its frame from.
pub fn first_report_page(doc: &Document) -> Option<PageId> {
    let is_one = |page: &&PageId| kind_of(doc, **page).is_some_and(|kind| kind != GenKind::Cover);
    doc.page_order().iter().find(is_one).copied()
}

/// Whether the project has a page worked out from the report models: a report (its sheet count needs them), or a panel
/// layout with BOM refs or its cable entries listed.
pub fn has_bom_page(doc: &Document) -> bool {
    doc.pages().iter().any(|(id, p)| p.kind.generated_kind().is_some_and(GenKind::needs_reports) || layout_shows_reports(doc, *id, p))
}

/// Whether what `page` shows is worked out from the report models: a report, the contents (each report's sheets have their
/// own numbers), or a panel layout with BOM refs or its cable entries listed.
pub fn shows_reports(doc: &Document, page: PageId) -> bool {
    doc.pages()
        .get(&page)
        .is_some_and(|p| p.kind.generated_kind().is_some_and(|k| k.needs_reports() || k == GenKind::Contents) || layout_shows_reports(doc, page, p))
}

fn layout_shows_reports(doc: &Document, page: PageId, p: &ecad_model::Page) -> bool {
    p.kind.enclosure().is_some() && (p.panel_labels.shows_bom_refs() || crate::panel::layout::lists_cables(doc, page))
}

/// The strip a `connection_points` page shows, if it names one.
pub fn strip_of(doc: &Document, page: PageId) -> Option<ecad_model::DeviceId> {
    doc.pages().get(&page)?.kind.strip()
}

/// The strips a `connection_points` page shows, in tag order.
fn strips_shown<'o>(doc: &Document, page: PageId, o: &'o ReportModels) -> Vec<&'o crate::terminal_strips::strip_model::StripData> {
    match strip_of(doc, page) {
        Some(c) => o.strips.get(c).into_iter().collect(),
        None => o.sorted_strips(),
    }
}

/// How many sheets a terminal plan needs: each strip starts a sheet, its heading repeated on
/// each sheet it runs onto (O(strips)).
fn terminal_block_sheets(doc: &Document, page: PageId, o: &ReportModels) -> usize {
    // Kept per strip and in total: no walk of the rows.
    match strip_of(doc, page) {
        Some(c) => o.strips.get(c).map_or(1, |s| s.sheets(rows_per_sheet(doc, page))),
        None => o.strips.sheets(rows_per_sheet(doc, page)),
    }
}

/// The sheets of a table whose row `i` is a heading when `heads[i]` is `Some`: (first row, end,
/// the heading to repeat as `(cont.)` at the top). A continued heading takes a row of the
/// sheet, so every sheet holds at most [`rows_per_sheet`] lines.
pub fn paginate(heads: &[Option<String>], per: usize) -> Vec<(usize, usize, Option<String>)> {
    paginate_with(heads, Breaks::Anywhere, per)
}

/// Where a table may go on to the next sheet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Breaks<'a> {
    /// After any row, once the sheet is full.
    Anywhere,
    /// Before every heading and each of these rows (in order), and where a sheet is full (the terminal plan: each strip
    /// from a new sheet, and each terminal chosen to start one).
    EveryHeading(&'a [usize]),
    /// Between groups: a group that fits on one sheet is never split. One too long for a sheet starts where the last
    /// ended, with at least `lead` of its rows (its heading, a ruled table's header row, a row) on that sheet.
    BetweenGroups { lead: usize },
}

impl Breaks<'_> {
    /// The BOM's groups under headings.
    pub(crate) const TOGETHER: Breaks<'static> = Breaks::BetweenGroups { lead: 2 };
}

/// [`paginate`], going on to the next sheet where `breaks` says.
pub fn paginate_with(heads: &[Option<String>], breaks: Breaks<'_>, per: usize) -> Vec<(usize, usize, Option<String>)> {
    let n = heads.len();
    let mut out = Vec::new();
    let mut start = 0;
    let mut current: Option<String> = None;
    loop {
        let cont = if start > 0 && start < n && heads.get(start).is_some_and(Option::is_none) { current.clone() } else { None };
        let cap = per.max(2) - usize::from(cont.is_some());
        let mut end = (start + cap).min(n);
        let is_head = |i: &usize| heads.get(*i).is_some_and(Option::is_some);
        match breaks {
            Breaks::Anywhere => {}
            Breaks::EveryHeading(rows) => end = (start + 1..end).find(|i| is_head(i) || rows.binary_search(i).is_ok()).unwrap_or(end),
            // The group the sheet would break off in, if it begins on this sheet below others.
            Breaks::BetweenGroups { lead } if end < n && !is_head(&end) => {
                if let Some(head) = (start + 1..end).rev().find(is_head) {
                    let fits = (head + 1..=head.saturating_add(per.max(2)).min(n)).any(|i| i == n || is_head(&i));
                    if fits || end - head < lead {
                        end = head;
                    }
                }
            }
            Breaks::BetweenGroups { .. } => {}
        }
        for h in heads.get(start..end).unwrap_or_default().iter().flatten() {
            current = Some(h.clone());
        }
        out.push((start, end, cont));
        if end >= n {
            break;
        }
        start = end;
    }
    out
}

/// Rows a sheet of a ruled table holds of the `per` it has room for: one is its header row, repeated on every sheet.
fn ruled_rows(per: usize) -> usize {
    per.saturating_sub(1).max(2)
}

/// Whether generated page `page` is a table of rows, one line for each or more.
fn is_table(doc: &Document, page: PageId, kind: GenKind) -> bool {
    match kind {
        GenKind::TerminalBlocks => crate::terminal_strips::pages::style_of(doc, page) == crate::terminal_strips::pages::Style::Table,
        GenKind::Revisions | GenKind::Report => true,
        GenKind::Cover | GenKind::Contents | GenKind::IoTest | GenKind::Network | GenKind::PlcNodes => false,
    }
}

/// How many sheets `page` prints on.
pub fn sheets_of(doc: &Document, page: PageId, reports: Option<&ReportModels>) -> usize {
    let per = rows_per_sheet(doc, page);
    let kind = kind_of(doc, page);
    // A table narrower than on A3 has lines of its own.
    if let Some(kind) = kind.filter(|k| is_table(doc, page, *k))
        && narrow(doc, page) < 1.0
    {
        return Laid::shared(doc, page, kind, reports).sheets.len().max(1);
    }
    let rows = match kind {
        None | Some(GenKind::Cover) => return 1,
        Some(GenKind::Contents) => return contents_sheets(doc, page, reports, per),
        Some(GenKind::Revisions) => crate::releases::revisions::issued(doc).len(),
        // A graphic page counts its strips' kept graphic sheets.
        Some(GenKind::TerminalBlocks) if crate::terminal_strips::pages::style_of(doc, page) == crate::terminal_strips::pages::Style::Graphic => {
            return reports.map_or(1, |o| crate::terminal_strips::pages::sheets(doc, page, o));
        }
        Some(GenKind::TerminalBlocks) => return reports.map_or(1, |o| terminal_block_sheets(doc, page, o)),
        Some(GenKind::IoTest) => {
            return reports.map_or(1, |o| crate::plc::testsheet::pack(&o.plc, &o.plc.test_groups(doc, narrow(doc, page)), per).len().max(1));
        }
        Some(GenKind::Network) => return crate::devices::network_page::sheets_of(doc, page),
        // Nodes packed on sheets, from the kept slot counts.
        Some(GenKind::PlcNodes) => return reports.map_or(1, |o| crate::plc::sheets::node_sheets(doc, page, &o.plc)),
        Some(GenKind::Report) => return Laid::shared(doc, page, GenKind::Report, reports).sheets.len().max(1),
    };
    rows.div_ceil(per).max(1)
}

/// The number of sheet `i` (0-based) of a generated page numbered `number`:
/// its trailing digits plus `i`, keeping their width (`400` → `401`, `0090` → `0091`, `B10` →
/// `B11`); without trailing digits, `N`, `N2`, `N3`… Sheet 0 is the number itself.
pub fn sheet_number(number: &str, i: usize) -> String {
    if i == 0 {
        return number.to_string();
    }
    let head = number.trim_end_matches(|c: char| c.is_ascii_digit());
    let digits = number.get(head.len()..).unwrap_or_default();
    if !digits.is_empty()
        && let Ok(n) = digits.parse::<u64>()
        && let Some(m) = u64::try_from(i).ok().and_then(|i| n.checked_add(i))
    {
        let width = digits.len();
        return format!("{head}{m:0width$}");
    }
    format!("{number}{}", i.saturating_add(1))
}

/// The numbers of every sheet of `page` (one for an ordinary page), its shown number first.
pub fn sheet_numbers(doc: &Document, book: &Book, page: PageId, reports: Option<&ReportModels>) -> Vec<String> {
    let n = book.number(doc, page);
    (0..sheets_of(doc, page, reports)).map(|i| sheet_number(&n, i)).collect()
}

/// The page whose continuation sheet (2nd or later) is numbered `number`, and that sheet's index:
/// continuation numbers count as taken. O(generated pages × their sheets).
pub fn continuation_of(doc: &Document, book: &Book, number: &str, reports: Option<&ReportModels>) -> Option<(PageId, usize)> {
    book.order.iter().filter(|p| kind_of(doc, **p).is_some()).find_map(|p| {
        let n = book.number(doc, *p);
        (1..sheets_of(doc, *p, reports)).find(|i| sheet_number(&n, *i).eq_ignore_ascii_case(number.trim())).map(|i| (*p, i))
    })
}

/// The refusal of typing `number` when it is sheet `i` of `page`.
pub(crate) fn continuation_taken(doc: &Document, number: &str, page: PageId, i: usize) -> String {
    let title = doc.pages().get(&page).map(|p| p.title.as_str()).unwrap_or_default();
    let owner = ecad_model::document::book::page_number(doc, page);
    format!("Number {number} is sheet {} of page {owner} ({title}).", i.saturating_add(1))
}

/// The Checks rows of continuation sheets that took another page's number: a
/// table grew, so the book still prints and the two sheets share the number until the user
/// renumbers. Each row is on the other page. O(pages + generated pages × their sheets).
pub(crate) fn continuation_checks(doc: &Document, reports: Option<&ReportModels>) -> Vec<crate::checks::Check> {
    use crate::checks::{Check, Fix, Kind, Object};
    let book = Book::of(doc);
    let mut by_number: std::collections::HashMap<String, PageId> = std::collections::HashMap::new();
    for p in &book.order {
        by_number.entry(book.number(doc, *p).to_ascii_lowercase()).or_insert(*p);
    }
    let mut out = Vec::new();
    for p in book.order.iter().filter(|p| kind_of(doc, **p).is_some()) {
        let n = sheets_of(doc, *p, reports);
        if n < 2 {
            continue;
        }
        let number = book.number(doc, *p);
        let last = sheet_number(&number, n - 1);
        let title = doc.pages().get(p).map(|x| x.title.as_str()).unwrap_or_default();
        for i in 1..n {
            let taken = sheet_number(&number, i);
            if let Some(other) = by_number.get(&taken.to_ascii_lowercase()).filter(|o| *o != p) {
                out.push(Check {
                    kind: Kind::ContinuationClash,
                    page: Some(*other),
                    at: None,
                    object: Object::None,
                    said: {
                        let theirs = doc.pages().get(other).map(|x| x.title.as_str()).unwrap_or_default();
                        crate::checks::Sentence::new(
                            "{title} ({number}) runs to {last} and meets page {taken} ({theirs}). Renumber pages to make room.",
                        )
                        .with("title", Fill::name(About::Page(*p), title))
                        .with("number", Fill::own(number.clone()))
                        .with("last", Fill::own(last.clone()))
                        .with("taken", Fill::own(taken))
                        .with("theirs", Fill::own(theirs))
                    },
                    fix: Some(Fix::RenumberPage(*other)),
                });
            }
        }
    }
    out
}

/// How many sheets the whole book has (Total).
pub fn book_sheets_of(doc: &Document, reports: Option<&ReportModels>) -> usize {
    let extra: usize = doc.pages().iter().filter(|(_, p)| !p.kind.is_drawn()).map(|(id, _)| sheets_of(doc, *id, reports).saturating_sub(1)).sum();
    doc.page_order().len() + extra
}

/// The refusal of `ops` when they would draw on a generated page, before
/// anything is written. A cover is the exception: what the person draws on it (their own notes, an example built
/// from library symbols) is kept with the cover's generated blocks.
pub fn refusal(doc: &Document, ops: &[Op]) -> Option<String> {
    ops.iter()
        .filter_map(|op| match op {
            Op::AddItem { item, .. } => Some(item.page),
            Op::LinkRepresentation { rep, .. } => Some(rep.page),
            Op::ModifyItem { after, .. } => Some(after.page),
            _ => None,
        })
        .find_map(|p| kind_of(doc, p).filter(|k| *k != GenKind::Cover).map(|k| refusal_words(doc, p, k)))
}

/// `Page 900 is generated (Terminal plan). Draw on another page, or add one after it with +.` A report's page is named by
/// its report.
pub(crate) fn refusal_words(doc: &Document, page: PageId, kind: GenKind) -> String {
    let report = doc.pages().get(&page).and_then(|p| p.kind.report()).and_then(|id| ecad_model::objects::report::report(doc, id));
    let what = report.as_ref().map_or(kind.title(), |r| r.name.as_str());
    format!("Page {} is generated ({what}). Draw on another page, or add one after it with +.", book::page_number(doc, page))
}

/// The drawing area of a sheet in paper millimetres: left, bottom, right, top.
pub fn area(input: &crate::pages::frames::FrameInput) -> (f64, f64, f64, f64) {
    let (w, h) = (f64::from(input.sheet.width), f64::from(input.sheet.height));
    // The frame's margins and its block's height.
    let m = input.draw.margins;
    (m.left + 5.0, m.bottom + input.keep_out() + 5.0, w - m.right - 5.0, h - m.top - 5.0)
}

/// A table row: cells, and whether it is a heading (BOM location blocks, strips).
#[derive(Debug, Clone, Default)]
pub struct TRow {
    pub cells: Vec<String>,
    pub heading: bool,
    /// The terminal plan's marks.
    pub marks: Marks,
    /// What it is a line of; `None` for a heading, a total and words said in place of rows.
    pub of: Option<LineOf>,
}

/// What a line of a report page was made from. It names one row of the list the page is made from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineOf {
    /// Line `n` of the table of the report the page shows; the rows it stands for are [`crate::reports::kept::Listed::rows_of`] it.
    Row(usize),
    /// Level `row` of the terminals of `strip`, as its [`StripData`](crate::terminal_strips::strip_model::StripData) has them.
    Terminal { strip: DeviceId, row: usize },
    /// Accessory `nth` between the terminals of `strip`, counted from its start.
    Accessory { strip: DeviceId, nth: usize },
    /// Channel `index` of a PLC slot.
    Channel { slot: DeviceId, index: u32 },
    /// A PLC slot.
    Slot(DeviceId),
    /// A device on the networks.
    OnNetwork(DeviceId),
    /// A page of the book.
    Page(PageId),
    /// Issued revision `n`, the newest first.
    Revision(usize),
}

/// Where a printed reference goes when it is clicked in a PDF.
#[derive(Debug, Clone, PartialEq)]
pub enum Goes {
    /// To sheet `sheet` (0-based) of `page`, and to the point `at` on it where that is known.
    Page { page: PageId, sheet: usize, at: Option<Pt> },
    /// To a web address.
    Web(WebAddress),
}

impl Goes {
    /// To the point `at` on `page`.
    pub fn spot((page, at): (PageId, Pt)) -> Goes {
        Goes::Page { page, sheet: 0, at: Some(at) }
    }
}

/// What a row draws beyond its text, and where its cells go.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Marks {
    /// The columns whose text goes somewhere when it is clicked in a PDF.
    pub goes: Vec<(usize, Goes)>,
    /// Column of the terminal box (its label centred in a 6 × 4 mm box).
    pub terminal_block_box: Option<usize>,
    /// The cell that runs on over the next one, which is empty.
    pub spans: Option<usize>,
    /// The bridge column and the bridges whose dots this row carries there: each one's lane and group.
    pub bridges: Option<(usize, Vec<(usize, usize)>)>,
    /// Each cable column whose cable has a core on this row, and whether the row starts the cable's bracket or carries it on.
    pub cables: Vec<(usize, bool)>,
    /// A row of a ruled table (the ruled BOM page, the cable list): its cells boxed by column rules.
    pub ruled: bool,
    /// The ruled table's header row: the column names, in the header style.
    pub header: bool,
    /// The next row carries on this one's cells (a long list of tags on more lines): no rule under it.
    pub continues: bool,
    /// A terminal plan goes on to a new sheet at this row.
    pub new_sheet: bool,
}

impl Marks {
    /// Where the text in column `c` goes.
    pub fn goes_at(&self, c: usize) -> Option<&Goes> {
        self.goes.iter().find(|(at, _)| *at == c).map(|(_, g)| g)
    }
}

/// What a generated page shows: (columns with A3 widths, rows).
fn table(doc: &Document, kind: GenKind, reports: Option<&ReportModels>) -> (Vec<(String, f64)>, Vec<TRow>) {
    if kind == GenKind::Revisions {
        return revision_list(doc);
    }
    let (cols, rows) = table_static(doc, kind, reports);
    (cols.iter().map(|c| (Language::of(doc).say(c.heading).to_string(), c.width)).collect(), rows)
}

/// A generated page's column: its heading in English and its A3 width.
#[derive(Debug, Clone, Copy)]
struct Col {
    heading: &'static str,
    width: f64,
}

/// The columns `(heading, width)` names.
fn plain(cols: &[(&'static str, f64)]) -> Vec<Col> {
    cols.iter().map(|(heading, width)| Col { heading, width: *width }).collect()
}

/// The revision list: the revisions page's columns ([`crate::releases::revisions::page_columns`]), then Version, across
/// the A3 area (Version keeps 60 mm).
fn revision_list(doc: &Document) -> (Vec<(String, f64)>, Vec<TRow>) {
    const VERSION_MM: f64 = 60.0;
    let lang = Language::of(doc);
    let row = |cells: Vec<String>| TRow { cells, ..TRow::default() };
    let columns = crate::releases::revisions::page_columns(doc);
    let (widths, _) = crate::releases::revisions::widths(&columns, A3_AREA - VERSION_MM);
    let mut cols: Vec<(String, f64)> = columns.iter().zip(&widths).map(|(c, w)| (c.shown(lang).to_string(), *w)).collect();
    cols.push((lang.say("Version").into(), VERSION_MM));
    let issued = crate::releases::revisions::issued(doc);
    let rows = if issued.is_empty() {
        let mut cells = vec![String::new(); columns.len()];
        if let Some(i) = columns.iter().position(|c| c.field == "description")
            && let Some(c) = cells.get_mut(i)
        {
            *c = lang.say("No revisions issued yet.").into();
        }
        vec![row(cells)]
    } else {
        let mut issued = issued;
        if crate::defaults::print::revision_order(doc) == crate::defaults::print::RevisionOrder::Oldest {
            issued.reverse();
        }
        // Counted from the newest, whichever way they are printed.
        let nth = |r: &crate::releases::revisions::Revision| issued.iter().filter(|x| x.n > r.n).count();
        // Dates as the project prints them; a signature or its date not given reads `---`.
        let signed = |f: &str| crate::releases::revisions::SIGNED.iter().any(|(name, date)| f == *name || f == *date);
        issued
            .iter()
            .map(|r| {
                let mut c: Vec<String> = columns
                    .iter()
                    .map(|col| if r.get(&col.field).is_empty() && signed(&col.field) { "---".to_string() } else { r.printed(doc, &col.field) })
                    .collect();
                c.push(issued_cell(lang, r));
                TRow { of: Some(LineOf::Revision(nth(r))), ..row(c) }
            })
            .collect()
    };
    (cols, rows)
}

/// The Issued cell of a revision row: `Rev A` once issued.
fn issued_cell(lang: Language, r: &crate::releases::revisions::Revision) -> String {
    if r.issued { lang.said(&Sentence::new("Rev {rev}").with("rev", r.rev())) } else { String::new() }
}

/// About how many millimetres a character of the report table text takes, for wrapping a long list of tags.
const TABLE_CHAR_MM: f64 = 1.45;

/// About how many characters a line of a report table column `width` mm wide holds.
fn chars_in(width: f64) -> usize {
    ((width - 2.0) / TABLE_CHAR_MM).floor().max(4.0) as usize
}

/// A comma-separated list broken into lines of at most `per` characters, at its commas (a single item longer than a
/// line keeps a line of its own).
fn wrap_list(text: &str, per: usize) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut line = String::new();
    for item in text.split(", ") {
        let add = if line.is_empty() { item.chars().count() } else { line.chars().count() + 2 + item.chars().count() };
        if !line.is_empty() && add > per {
            out.push(format!("{line},"));
            line = item.to_string();
        } else if line.is_empty() {
            line = item.to_string();
        } else {
            line = format!("{line}, {item}");
        }
    }
    out.push(line);
    out
}

fn table_static(doc: &Document, kind: GenKind, reports: Option<&ReportModels>) -> (Vec<Col>, Vec<TRow>) {
    let row = |cells: Vec<String>| TRow { cells, ..TRow::default() };
    let lang = Language::of(doc);
    match kind {
        GenKind::Cover => (Vec::new(), Vec::new()),
        GenKind::Contents => {
            let b = Book::of(doc);
            // Each page's Rev and Date: the book's newest issued revision.
            let newest = crate::releases::revisions::issued(doc).into_iter().next();
            let rev = newest.as_ref().map(|r| r.rev().to_string()).unwrap_or_default();
            let date = newest.as_ref().map(|r| crate::defaults::print::date_text(doc, r.get("date"))).unwrap_or_default();
            // One line per page of the book: a report's every sheet, each by its own number.
            let rows = b
                .order
                .iter()
                .flat_map(|p| {
                    let folder = book::folder_of(doc, *p).filter(|f| doc.folders().contains_key(f));
                    let title = doc.pages().get(p).map(|x| x.title.to_string()).unwrap_or_default();
                    let path = crate::releases::revisions::folder_path(doc, folder);
                    let (rev, date) = (rev.clone(), date.clone());
                    sheet_numbers(doc, b, *p, reports).into_iter().enumerate().map(move |(sheet, n)| {
                        // Its number and its title both go to the sheet.
                        let to = Goes::Page { page: *p, sheet, at: None };
                        let marks = Marks { goes: vec![(0, to.clone()), (3, to)], ..Marks::default() };
                        TRow {
                            cells: vec![n, rev.clone(), date.clone(), title.clone(), path.clone()],
                            heading: false,
                            marks,
                            of: Some(LineOf::Page(*p)),
                        }
                    })
                })
                .collect();
            (plain(&[("Page", 25.0), ("Rev", 15.0), ("Date", 30.0), ("Description", 190.0), ("Folder", 130.0)]), rows)
        }
        GenKind::Revisions => {
            let issued = crate::releases::revisions::issued(doc);
            let rows = if issued.is_empty() {
                vec![row(vec![String::new(), String::new(), lang.say("No revisions issued yet.").into()])]
            } else {
                issued
                    .iter()
                    .enumerate()
                    .map(|(n, r)| {
                        let mut c: Vec<String> = r.fields.iter().take(6).cloned().collect();
                        c.push(issued_cell(lang, r));
                        TRow { of: Some(LineOf::Revision(n)), ..row(c) }
                    })
                    .collect()
            };
            let cols = plain(&[
                ("Rev", 15.0),
                ("Date", 25.0),
                ("Description", 200.0),
                ("Drawn", 30.0),
                ("Checked", 30.0),
                ("Approved", 30.0),
                ("Version", 60.0),
            ]);
            (cols, rows)
        }
        // Drawn by `terminal_block_rows`.
        GenKind::TerminalBlocks => (plain(&TERMINAL_BLOCK_COLUMNS), Vec::new()),
        // Drawn by `crate::plc::sheets`.
        GenKind::PlcNodes | GenKind::IoTest => (Vec::new(), Vec::new()),
        // Drawn by `crate::devices::network_page`.
        GenKind::Network => (Vec::new(), Vec::new()),
        // Laid out by its page, which names it ([`report_rows`]).
        GenKind::Report => (Vec::new(), Vec::new()),
    }
}

/// Column widths on A3 from each column's own width, Description taking what is left (at least [`REST_MM`]).
fn list_widths<C: Copy>(columns: &[C], width: impl Fn(C) -> Option<f64>) -> Vec<f64> {
    let fixed: f64 = columns.iter().filter_map(|c| width(*c)).sum();
    columns.iter().map(|c| width(*c).unwrap_or_else(|| (A3_AREA - fixed).max(REST_MM))).collect()
}

/// `text` broken into lines of at most `per` characters at its spaces; a word longer than a line keeps a line of its
/// own (drawn narrower to fit).
fn wrap_words(text: &str, per: usize) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut line = String::new();
    for word in text.split(' ').filter(|w| !w.is_empty()) {
        if !line.is_empty() && line.chars().count() + 1 + word.chars().count() > per {
            out.push(std::mem::take(&mut line));
        }
        if !line.is_empty() {
            line.push(' ');
        }
        line.push_str(word);
    }
    out.push(line);
    out
}

/// `text` in a column `width` wide as lines that are never cut: broken at its spaces, and a word longer than a line
/// after its last `_`, `.`, `:`, `/` or `-` that fits, else where the line is full.
pub(crate) fn whole_lines(text: &str, width: f64) -> Vec<String> {
    let per = ((width - 2.0) / TABLE_CHAR_MM).floor().max(4.0) as usize;
    let mut out = Vec::new();
    for line in wrap_words(text, per) {
        let mut rest: Vec<char> = line.chars().collect();
        while rest.len() > per {
            let at = rest.iter().take(per).rposition(|c| "_.:/-".contains(*c)).filter(|i| *i > 0).map_or(per, |i| i + 1);
            let tail = rest.split_off(at);
            out.push(rest.into_iter().collect());
            rest = tail;
        }
        out.push(rest.into_iter().collect());
    }
    out
}

/// A cell's laid lines: wrapped at its column's width when it `wraps` and is wider, else itself.
fn cell_lines(cell: &str, width: f64, wraps: bool) -> Vec<String> {
    let per = chars_in(width);
    if wraps && cell != MISSING && cell.chars().count() > per { wrap_words(cell, per) } else { vec![cell.to_string()] }
}

/// The description of the location or function shown as `designation`, if it has one.
fn described(doc: &Document, a: Aspect, designation: &str) -> Option<String> {
    crate::language::description(doc, a, &crate::locations::designations::find(doc, a, designation)?.key)
}

/// Location `tag` with its description, where the list has one: `+CP1 - Control panel`.
pub(crate) fn described_location(doc: &Document, tag: &str) -> String {
    with_description(doc, Aspect::Location, tag)
}

/// The location or function `tag` with its description, where the list has one.
pub(crate) fn with_description(doc: &Document, a: Aspect, tag: &str) -> String {
    described(doc, a, tag).map_or_else(|| tag.to_string(), |d| format!("{tag} - {d}"))
}

/// The least width of a column that takes what the others leave.
const REST_MM: f64 = 40.0;

/// How much wider than its own width a report's column is drawn at most, where its columns do not fill the page.
const WIDEST: f64 = 2.0;

/// The widths a report's columns are drawn at on A3: one with no width of its own takes what the others leave; with none such
/// they share the page, each at most [`WIDEST`] its own. With too many for the page, each keeps the room `least` says while
/// there is that much, and they share what is left.
fn report_widths(own: &[Option<f64>], least: &[f64]) -> Vec<f64> {
    let widths = list_widths(own, |w| w);
    let all = widths.iter().sum::<f64>().max(1.0);
    let floor = |i: usize, w: f64| least.get(i).map_or(0.0, |l| l.min(w));
    let floors: f64 = widths.iter().enumerate().map(|(i, w)| floor(i, *w)).sum();
    if all <= A3_AREA || floors >= A3_AREA {
        let scale = (A3_AREA / all).min(WIDEST);
        return widths.iter().map(|w| w * scale).collect();
    }
    let share = (A3_AREA - floors) / (all - floors);
    widths.iter().enumerate().map(|(i, w)| floor(i, *w) + (w - floor(i, *w)) * share).collect()
}

/// The columns to take off report page `page`, by their place in its report, so that those left have the width they need:
/// the last ones, and never the first. Empty while they all have it. A page with too many keeps the height of its text, whole:
/// its columns are squeezed together, and a text goes on over more lines, each up to [`NARROWED`] times narrower.
pub fn too_many_columns(doc: &Document, page: PageId) -> Vec<usize> {
    let Some(report) = doc.pages().get(&page).and_then(|p| p.kind.report()).and_then(|id| ecad_model::objects::report::report(doc, id)) else {
        return Vec::new();
    };
    let (own, more) = crate::reports::kept::own_widths(doc, &report);
    let room = A3_AREA * narrow(doc, page);
    let mut need: f64 = own.iter().map(|(_, w)| w.unwrap_or(REST_MM)).sum::<f64>() + more;
    let mut off = Vec::new();
    for (i, w) in own.iter().skip(1).rev() {
        if need <= room {
            break;
        }
        need -= w.unwrap_or(REST_MM);
        off.push(*i);
    }
    off.reverse();
    off
}

/// How many times the characters its column holds a line of a report has at most: it is drawn that much narrower, and a longer
/// one would be cut.
const NARROWED: f64 = 1.5;

/// The room a column has beside its heading.
const HEADING_GAP_MM: f64 = 3.0;

/// `lines` of a column `width` wide, with each that would be cut there gone on in the next.
fn uncut(lines: Vec<String>, width: f64) -> Vec<String> {
    let most = (chars_in(width) as f64 * NARROWED) as usize;
    lines.into_iter().flat_map(|l| if l.chars().count() > most { whole_lines(&l, width) } else { vec![l] }).collect()
}

/// The things row `row` reads across the page, if it has several.
fn across_at(drawn: &crate::reports::kept::Drawn, row: usize) -> &[crate::reports::kept::Across] {
    let at = drawn.across.binary_search_by_key(&row, |(r, _)| *r).ok();
    at.and_then(|i| drawn.across.get(i)).map_or(&[], |(_, all)| all)
}

/// The cells of row `row` of a report as laid lines: a text wider than its column goes on in the same column on the lines
/// below, then what the row says under itself. Each thing it reads across starts on one line in all its columns.
fn report_lines(drawn: &crate::reports::kept::Drawn, row: usize, cells: Vec<String>, widths: &[f64], lang: Language) -> Vec<Vec<String>> {
    let of = |c: usize, text: &str| {
        let (width, flag) = (widths.get(c).copied().unwrap_or_default(), |v: &[bool]| v.get(c) == Some(&true));
        uncut(if flag(&drawn.lists) { wrap_list(text, chars_in(width)) } else { cell_lines(text, width, flag(&drawn.wraps)) }, width)
    };
    let mut lines: Vec<Vec<String>> = cells.iter().enumerate().map(|(c, text)| of(c, text)).collect();
    for (i, across) in across_at(drawn, row).iter().enumerate() {
        let laid: Vec<Option<Vec<String>>> = across.iter().enumerate().map(|(c, cell)| cell.as_ref().map(|t| of(c, &lang.cell(t)))).collect();
        let high = laid.iter().flatten().map(Vec::len).max().unwrap_or(0);
        for (column, laid) in lines.iter_mut().zip(laid) {
            let Some(mut laid) = laid else { continue };
            laid.resize(high, String::new());
            if i == 0 {
                column.clear();
            }
            column.extend(laid);
        }
    }
    let first = drawn.more.partition_point(|(r, ..)| *r < row);
    for (_, c, words) in drawn.more.iter().skip(first).take_while(|(r, ..)| *r == row) {
        if let (Some(cell), Some(w)) = (lines.get_mut(*c), widths.get(*c)) {
            cell.extend(wrap_list(words, chars_in(*w)));
        }
    }
    lines
}

/// The columns and rows of report page `page`: its rows, on more lines where a text is long, under the report's headings.
fn report_rows(doc: &Document, page: PageId, o: &ReportModels) -> (Vec<(String, f64)>, Vec<TRow>) {
    let lang = Language::of(doc);
    let said = |text: &str| TRow { cells: vec![lang.say(text).to_string()], marks: Marks { spans: Some(0), ..Marks::default() }, ..TRow::default() };
    let Some(l) = doc.pages().get(&page).and_then(|p| p.kind.report()).and_then(|id| o.listed(doc, id)) else {
        return (vec![(String::new(), A3_AREA)], vec![said("The report this page shows is no longer in the project.")]);
    };
    let drawn = &l.drawn;
    let name = |i: usize| if l.table.named(i) { l.table.heading(i).to_string() } else { lang.say(l.table.heading(i)).to_string() };
    // The text is as high on a smaller sheet, so its lines are shorter there.
    let scale = narrow(doc, page);
    // A heading has one line, so its column stays wide enough for it at its narrowest.
    let heading = |i: usize| (name(i).chars().count() as f64 * TABLE_CHAR_MM / NARROWED + HEADING_GAP_MM) / scale;
    let widths = report_widths(&drawn.widths, &(0..drawn.widths.len()).map(heading).collect::<Vec<_>>());
    let cols: Vec<(String, f64)> = widths.iter().enumerate().map(|(i, w)| (name(i), *w)).collect();
    let widths: Vec<f64> = widths.into_iter().map(|w| w * scale).collect();
    // A ruled table has its header row under each heading, or at its top.
    let header = || TRow {
        cells: cols.iter().map(|(name, _)| name.clone()).collect(),
        marks: Marks { ruled: true, header: true, ..Marks::default() },
        ..TRow::default()
    };
    let laid = |lines: Vec<Vec<String>>, goes: &[(usize, Goes)], of: Option<LineOf>| -> Vec<TRow> {
        let n = lines.iter().map(Vec::len).max().unwrap_or(1).max(1);
        let row = |i: usize| TRow {
            cells: lines.iter().map(|l| l.get(i).cloned().unwrap_or_default()).collect(),
            heading: false,
            marks: Marks { ruled: drawn.ruled, continues: i + 1 < n, goes: goes.to_vec(), ..Marks::default() },
            of,
        };
        (0..n).map(row).collect()
    };
    let mut headings = l.headings.iter().peekable();
    let mut rows = Vec::with_capacity(l.table.rows.len() + l.headings.len());
    if drawn.ruled && l.headings.first().is_none_or(|(at, _)| *at > 0) && !(l.table.rows.is_empty() && drawn.after.is_some()) {
        rows.push(header());
    }
    for (i, r) in l.table.rows.iter().enumerate() {
        if let Some((_, h)) = headings.next_if(|(at, _)| *at == i) {
            rows.push(TRow { cells: vec![lang.cell(h)], heading: true, ..TRow::default() });
            rows.extend(drawn.ruled.then(header));
        }
        let first = drawn.goes.partition_point(|(row, ..)| *row < i);
        let goes: Vec<(usize, Goes)> = drawn.goes.iter().skip(first).take_while(|(row, ..)| *row == i).map(|(_, c, to)| (*c, to.clone())).collect();
        let mut cells: Vec<String> = r.iter().map(|c| lang.cell(c)).collect();
        let first = drawn.instead.partition_point(|(row, ..)| *row < i);
        for (_, c, said) in drawn.instead.iter().skip(first).take_while(|(row, ..)| *row == i) {
            if let Some(cell) = cells.get_mut(*c) {
                *cell = lang.cell(said);
            }
        }
        rows.extend(laid(report_lines(drawn, i, cells, &widths, lang), &goes, Some(LineOf::Row(i))));
    }
    if let Some((heading, after)) = &drawn.after {
        rows.push(TRow { cells: vec![lang.cell(heading)], heading: true, ..TRow::default() });
        rows.extend(drawn.ruled.then(header));
        rows.extend(
            after.iter().flat_map(|r| laid(report_lines(drawn, usize::MAX, r.iter().map(|c| lang.cell(c)).collect(), &widths, lang), &[], None)),
        );
    } else if l.table.rows.is_empty() {
        rows.push(said(drawn.none));
    }
    (cols, rows)
}

/// What report page `page` covers, in one line for under its title: `+CP1 and all in it. Size is 0.75. 64 of 212 wires`.
/// `None` for a page of another kind.
pub fn covers(doc: &Document, page: PageId, reports: Option<&ReportModels>) -> Option<String> {
    let lang = Language::of(doc);
    let l = reports?.listed(doc, doc.pages().get(&page)?.kind.report()?)?;
    Some(l.covers.iter().map(|s| lang.said(s)).collect::<Vec<_>>().join(". "))
}

/// The terminal plan's columns with their A3 widths: each clamp's target, cable, core and wire, mirrored about the
/// terminal, so a cable shows on the side it lands on.
const TERMINAL_BLOCK_COLUMNS: [(&str, f64); 11] = [
    ("Clamp 1 target", 58.0),
    ("Cable", 20.0),
    ("Core", 14.0),
    ("Clamp 1 wire", 28.0),
    ("Terminal", 16.0),
    ("Jumper bars, bridges", 46.0),
    ("Clamp 2 wire", 28.0),
    ("Cable", 20.0),
    ("Core", 14.0),
    ("Clamp 2 target", 58.0),
    ("Place", 24.0),
];

/// The terminal plan's Terminal column.
const TERMINAL_COLUMN: usize = 4;
/// The terminal plan's Cable columns: clamp 1's and clamp 2's.
const CABLE_COLUMNS: [usize; 2] = [1, 7];

/// `what`, carried on from the sheet before: `-W01 (cont.)`.
pub fn continued(what: String) -> Sentence {
    Sentence::new("{what} (cont.)").with("what", what)
}

/// Names each cable carried onto a further sheet on that sheet's first row, as `-W01 (cont.)`: its name is otherwise only
/// on its first line, a sheet back.
fn name_carried_cables(lang: Language, rows: &mut [TRow], sheets: &[(usize, usize, Option<String>)]) {
    for start in sheets.iter().map(|s| s.0).filter(|s| *s > 0) {
        let carried: Vec<usize> =
            rows.get(start).map_or_else(Vec::new, |r| r.marks.cables.iter().filter(|(_, starts)| !starts).map(|(c, _)| *c).collect());
        for c in carried {
            let started = |r: &&TRow| r.marks.cables.contains(&(c, true));
            let name = rows.get(..start).unwrap_or_default().iter().rev().find(started).and_then(|r| r.cells.get(c)).cloned();
            if let (Some(name), Some(cell)) = (name, rows.get_mut(start).and_then(|r| r.cells.get_mut(c))) {
                *cell = if name == MISSING { name } else { lang.said(&continued(name)) };
            }
        }
    }
}

/// The terminal plan's rows of `page`: per strip a heading, then one line per position and
/// conductor (a second conductor on one side on its own sub-row, labelled `3′`).
fn terminal_block_rows(doc: &Document, page: PageId, o: &ReportModels) -> Vec<TRow> {
    let style = doc.settings().reference_style();
    let lang = Language::of(doc);
    let mut rows = Vec::new();
    for s in strips_shown(doc, page, o) {
        let mut head = format!("{}  {}  {}", s.tag, s.location.clone().unwrap_or_else(|| "?".into()), lang.said(&s.counts()));
        if let Some(pn) = &s.manufacturer_part_no {
            head.push_str(&format!("  {}", lang.said(&Sentence::new("(part: {part})").with("part", pn.as_str()))));
        }
        // The terminals that are another part than their type's.
        for p in &s.own_parts {
            if let Some(pn) = &p.bought.manufacturer_part_no {
                let said = match p.positions.as_slice() {
                    [one] => Sentence::new("terminal {terminal} (part: {part})").with("terminal", one.as_str()),
                    several => Sentence::new("terminals {terminals} (part: {part})").with("terminals", several.join(", ")),
                };
                head.push_str(&format!("  {}", lang.said(&said.with("part", pn.as_str()))));
            }
        }
        // The accessory totals.
        let acc = s.acc.summary().iter().map(|a| lang.said(a)).collect::<Vec<_>>().join(", ");
        if !acc.is_empty() {
            head.push_str(&format!(" \u{b7} {acc}"));
        }
        rows.push(TRow { cells: vec![head], heading: true, ..TRow::default() });
        // The cable each side's last line carried: a cable's name shows on its first line only.
        let mut last_cable: [Option<ecad_model::CableId>; 2] = [None, None];
        let bridge_lines = s.bridge_lines();
        let mut accessories = 0;
        for item in s.plan(true) {
            let (ri, r) = match item {
                crate::terminal_strips::strip_model::PlanItem::Block(i, r) => (i, r),
                // A gap row is a full row, the part in Place: an end stop, an end plate or a partition is a mark across
                // Terminal and its word in Clamp 1 target; anything else says there what it is, between the terminals.
                crate::terminal_strips::strip_model::PlanItem::Gap { gap, acc } => {
                    let mut cells = vec![String::new(); TERMINAL_BLOCK_COLUMNS.len()];
                    let words = lang.said(&s.gap_words(acc));
                    let (words, mark, spans) = match acc {
                        Acc::Gap(GapItem::EndStop) => (words, "||".to_string(), None),
                        Acc::Gap(GapItem::EndPlate) => (words, "|".to_string(), None),
                        Acc::Gap(GapItem::Partition) => (words, "==".to_string(), None),
                        _ => (String::new(), words, Some(TERMINAL_COLUMN)),
                    };
                    let part = s.acc.gap_part(acc, crate::terminal_strips::checks::gap_pe(s, gap)).cloned().unwrap_or_else(|| "?".into());
                    for (i, v) in [(0, words), (TERMINAL_COLUMN, mark), (TERMINAL_BLOCK_COLUMNS.len() - 1, part)] {
                        if let Some(c) = cells.get_mut(i) {
                            *c = v;
                        }
                    }
                    let of = Some(LineOf::Accessory { strip: s.component, nth: accessories });
                    accessories += 1;
                    rows.push(TRow { cells, heading: false, marks: Marks { spans, ..Marks::default() }, of });
                    last_cable = [None, None];
                    continue;
                }
            };
            let of = Some(LineOf::Terminal { strip: s.component, row: ri });
            let marker = if s.acc.markers.contains(&r.label) { " []" } else { "" };
            let joins: String = {
                let at = s.jumper_bars_at(ri);
                let lanes = at.iter().map(|(l, _)| l.lane + 1).max().unwrap_or(0);
                let mut m = vec![' '; lanes];
                for (l, on) in &at {
                    if let Some(x) = m.get_mut(l.lane) {
                        *x = if *on { 'o' } else { ':' };
                    }
                }
                let m = m.into_iter().collect::<String>().trim_end().to_string();
                // Each bridge by its number; where the terminal breaks the net, the clamp each bar and each bridge is on.
                let bars = s.bar_clamps(ri).map_or(m.clone(), |clamps| format!("{m} {}", lang.said(&on_clamp(clamps))));
                let bridges = r.bridge_clamps().map(|b| lang.said(&bridge(b))).collect::<Vec<_>>().join(", ");
                match (bars.is_empty(), bridges.is_empty()) {
                    (_, true) => bars,
                    (true, false) => bridges,
                    (false, false) => format!("{bars}, {bridges}"),
                }
            };
            let dots: Vec<(usize, usize)> = bridge_lines.iter().filter(|b| b.points.iter().any(|p| p.0 == ri)).map(|b| (b.lane, b.group)).collect();
            // A PE mark only on a one-level PE terminal (an L/N/PE level shows `1.PE`).
            let pe_mark = r.pe && !r.ty.multi();
            if r.connection_point.is_none() {
                let mut cells = vec![String::new(); TERMINAL_BLOCK_COLUMNS.len()];
                if let Some(c) = cells.get_mut(0) {
                    *c = lang.say(r.state()).into();
                }
                if let Some(c) = cells.get_mut(TERMINAL_COLUMN) {
                    *c = if pe_mark { format!("{} PE{marker}", r.shown) } else { format!("{}{marker}", r.shown) };
                }
                if let Some(c) = cells.get_mut(TERMINAL_COLUMN + 1) {
                    *c = joins.clone();
                }
                rows.push(TRow {
                    cells,
                    heading: false,
                    marks: Marks { terminal_block_box: Some(TERMINAL_COLUMN), new_sheet: r.new_sheet, ..Marks::default() },
                    of,
                });
                last_cable = [None, None];
                continue;
            }
            let lines = r.lines();
            let (above, below) = (r.side(1), r.side(2));
            for i in 0..lines {
                let c1 = above.get(i).copied();
                let c2 = below.get(i).copied();
                let number = |c: Option<&crate::terminal_strips::strip_model::SideCell>| {
                    c.map_or_else(String::new, |c| c.number_said().map_or_else(|| MISSING.into(), |t| lang.said(&t)))
                };
                let q = |v: Option<&String>| v.cloned().unwrap_or_else(|| "?".into());
                let label = if i == 0 { format!("{}{marker}", r.shown) } else { format!("{}\u{2032}", r.shown) };
                let label = if pe_mark { format!("{label} PE") } else { label };
                // Each side's cable and core, where the cable lands; a cable's name on its first line.
                let mut side = |k: usize, c: Option<&crate::terminal_strips::strip_model::SideCell>| {
                    let cable = c.and_then(|c| c.cable.as_ref());
                    let starts = cable.is_some_and(|(id, _)| last_cable[k] != Some(*id));
                    last_cable[k] = cable.map(|(id, _)| *id);
                    let name = match cable {
                        Some((_, t)) if starts => t.clone().unwrap_or_else(|| "?".into()),
                        _ => String::new(),
                    };
                    let core = if cable.is_some() { c.map_or_else(String::new, |c| q(c.core.as_ref())) } else { String::new() };
                    (name, core, cable.map(|_| starts))
                };
                let (cable1, core1, mark1) = side(0, c1);
                let (cable2, core2, mark2) = side(1, c2);
                let cells = vec![
                    c1.map_or_else(String::new, |c| q(c.target.as_ref())),
                    cable1,
                    core1,
                    number(c1),
                    label,
                    if i == 0 { joins.clone() } else { String::new() },
                    number(c2),
                    cable2,
                    core2,
                    c2.map_or_else(String::new, |c| q(c.target.as_ref())),
                    if i == 0 { r.place.as_ref().map(|p| p.text(style)).unwrap_or_default() } else { String::new() },
                ];
                let marks = Marks {
                    terminal_block_box: (i == 0).then_some(TERMINAL_COLUMN),
                    bridges: (i == 0 && !dots.is_empty()).then(|| (TERMINAL_COLUMN + 1, dots.clone())),
                    cables: CABLE_COLUMNS.into_iter().zip([mark1, mark2]).filter_map(|(c, starts)| Some((c, starts?))).collect(),
                    new_sheet: i == 0 && r.new_sheet,
                    goes: r.go.map(|to| (TERMINAL_BLOCK_COLUMNS.len() - 1, Goes::spot(to))).into_iter().collect(),
                    ..Marks::default()
                };
                rows.push(TRow { cells, heading: false, marks, of });
            }
        }
    }
    if rows.is_empty() {
        rows.push(TRow { cells: vec![String::new(), String::new(), lang.say("No terminal strips yet.").into()], ..TRow::default() });
    }
    rows
}

/// The width of `page`'s drawing area against A3's when it is narrower, else 1.
pub fn narrow(doc: &Document, page: PageId) -> f64 {
    use ecad_model::document::sheet;
    let width = sheet::frame_width(&sheet::sheet_of(doc, page), &sheet::margins_of(doc, page)) - 10.0;
    (width / A3_AREA).clamp(0.1, 1.0)
}

/// `needs` fitted into `width`: a column that needs less than an equal share gets what it needs, the others share the
/// rest. What is left when all have what they need is shared out.
pub(crate) fn fitted_widths(needs: &[f64], width: f64) -> Vec<f64> {
    let total: f64 = needs.iter().sum();
    if total <= width {
        return needs.iter().map(|n| n * width / total.max(1.0)).collect();
    }
    let mut order: Vec<f64> = needs.to_vec();
    order.sort_by(f64::total_cmp);
    let (mut left, mut columns) = (width, order.len());
    for n in order {
        if n > left / columns as f64 {
            break;
        }
        left -= n;
        columns -= 1;
    }
    let share = left / columns.max(1) as f64;
    needs.iter().map(|n| n.min(share)).collect()
}

/// The width a column of a table needs for `chars` characters on a line, with a gap to the next.
pub(crate) fn width_for(chars: usize) -> f64 {
    chars as f64 * TABLE_CHAR_MM + 3.0
}

/// Gives the columns the widths their texts need on a drawing area `scale` as wide as A3's.
fn fit(cols: &mut [(String, f64)], rows: &[TRow], scale: f64) {
    let mut longest: Vec<usize> = cols.iter().map(|(name, _)| name.chars().count()).collect();
    for row in rows.iter().filter(|r| !r.heading) {
        for (c, (n, cell)) in longest.iter_mut().zip(&row.cells).enumerate() {
            if row.marks.spans != Some(c) {
                *n = (*n).max(cell.chars().count());
            }
        }
    }
    let needs: Vec<f64> = longest.into_iter().map(width_for).collect();
    for ((_, w), fitted) in cols.iter_mut().zip(fitted_widths(&needs, A3_AREA * scale)) {
        *w = fitted / scale;
    }
}

/// `rows` with each text too long for its column gone on in the lines below.
fn folded(cols: &[(String, f64)], rows: Vec<TRow>, scale: f64) -> Vec<TRow> {
    let width = |c: usize| cols.get(c).map_or(0.0, |(_, w)| w * scale);
    let mut out = Vec::with_capacity(rows.len());
    for row in rows {
        if row.heading || row.marks.header {
            out.push(row);
            continue;
        }
        let lines: Vec<Vec<String>> = (0..)
            .zip(&row.cells)
            .map(|(c, cell)| {
                let room = width(c) + if row.marks.spans == Some(c) { width(c + 1) } else { 0.0 };
                if row.marks.terminal_block_box == Some(c) { vec![cell.clone()] } else { whole_lines(cell, room) }
            })
            .collect();
        let n = lines.iter().map(Vec::len).max().unwrap_or(1).max(1);
        let (more, of) = (row.marks.continues, row.of);
        let carried = Marks { ruled: row.marks.ruled, cables: row.marks.cables.iter().map(|(c, _)| (*c, false)).collect(), ..Marks::default() };
        let mut marks = Some(row.marks);
        for i in 0..n {
            let mut m = marks.take().unwrap_or_else(|| carried.clone());
            m.continues = more || i + 1 < n;
            out.push(TRow { cells: lines.iter().map(|l| l.get(i).cloned().unwrap_or_default()).collect(), heading: false, marks: m, of });
        }
    }
    out
}

/// A table page laid out: its columns (A3 widths), rows, and sheets as [`paginate_with`] makes
/// them.
#[derive(Debug, Clone)]
pub struct Laid {
    pub cols: Vec<(String, f64)>,
    pub rows: Vec<TRow>,
    pub sheets: Vec<(usize, usize, Option<String>)>,
    /// The columns drawn at their right edge.
    pub right: Vec<usize>,
    /// Its headings are ruled off with the frame's line.
    pub strong_headings: bool,
}

impl Laid {
    /// [`Laid::of`], for a report page kept until the reports are worked out again: a long list is counted for the book's
    /// total and drawn sheet by sheet.
    pub fn shared(doc: &Document, page: PageId, kind: GenKind, reports: Option<&ReportModels>) -> std::sync::Arc<Laid> {
        let make = || Laid::of(doc, page, kind, reports);
        match reports.filter(|_| kind == GenKind::Report) {
            Some(o) => o.laid_page(page, make),
            None => std::sync::Arc::new(make()),
        }
    }

    pub fn of(doc: &Document, page: PageId, kind: GenKind, reports: Option<&ReportModels>) -> Laid {
        let (mut cols, mut rows) = table(doc, kind, reports);
        if kind == GenKind::TerminalBlocks
            && let Some(o) = reports
        {
            rows = terminal_block_rows(doc, page, o);
        }
        if kind == GenKind::Report
            && let Some(o) = reports
        {
            (cols, rows) = report_rows(doc, page, o);
        }
        let scale = narrow(doc, page);
        if scale < 1.0 {
            fit(&mut cols, &rows, scale);
            // A line for each page of the book, so the sheets can be counted without it.
            if kind != GenKind::Contents {
                rows = folded(&cols, rows, scale);
            }
        }
        let heads: Vec<Option<String>> = rows.iter().map(|r| r.heading.then(|| r.cells.first().cloned().unwrap_or_default())).collect();
        // A ruled table carried onto a sheet repeats its header row there: one row fewer per sheet.
        let ruled = rows.iter().any(|r| r.marks.ruled);
        let per = rows_per_sheet(doc, page);
        let new_sheets: Vec<usize> = rows.iter().enumerate().filter(|(_, r)| r.marks.new_sheet).map(|(i, _)| i).collect();
        let breaks = match kind {
            GenKind::TerminalBlocks => Breaks::EveryHeading(&new_sheets),
            GenKind::Report if report_new_sheets(doc, page, reports) => Breaks::EveryHeading(&[]),
            GenKind::Report if ruled => Breaks::BetweenGroups { lead: 3 },
            GenKind::Report => Breaks::TOGETHER,
            _ => Breaks::Anywhere,
        };
        let sheets = paginate_with(&heads, breaks, if ruled { ruled_rows(per) } else { per });
        if kind == GenKind::TerminalBlocks {
            name_carried_cables(Language::of(doc), &mut rows, &sheets);
        }
        let drawn = reports.filter(|_| kind == GenKind::Report).and_then(|o| listed_on(doc, page, o));
        let right = drawn.as_ref().filter(|_| !ruled).map(|l| l.drawn.right.clone()).unwrap_or_default();
        Laid { cols, rows, sheets, right, strong_headings: drawn.is_some_and(|l| l.drawn.strong_headings) }
    }
}

/// The report `page` shows, worked out.
fn listed_on(doc: &Document, page: PageId, o: &ReportModels) -> Option<std::sync::Arc<crate::reports::kept::Listed>> {
    doc.pages().get(&page).and_then(|p| p.kind.report()).and_then(|id| o.listed(doc, id))
}

/// Whether each heading of the report `page` shows starts a sheet.
fn report_new_sheets(doc: &Document, page: PageId, reports: Option<&ReportModels>) -> bool {
    reports.and_then(|o| listed_on(doc, page, o)).is_some_and(|l| l.new_sheets)
}

/// The sheet of `page` that point `at` of its side-by-side layout lies on (0-based, clamped to
/// its sheets) and the point on that sheet drawn alone at the origin.
pub fn sheet_at(doc: &Document, page: PageId, reports: Option<&ReportModels>, at: Pt) -> (usize, Pt) {
    let n = sheets_of(doc, page, reports);
    let spec = ecad_model::document::sheet::sheet_of(doc, page);
    let step = (f64::from(spec.width) + SHEET_GAP) * unit_scale(doc.settings().length_unit);
    if n < 2 || !step.is_finite() || step <= 0.0 || !at.x.is_finite() || at.x < step {
        return (0, at);
    }
    let i = ((at.x / step).floor().min((n - 1) as f64)).max(0.0);
    (i as usize, Pt::new(at.x - i * step, at.y))
}

/// The window of one sheet of `page` drawn alone (bottom-left, top-right) in model coordinates:
/// the sheet the page window shows.
pub fn sheet_window(doc: &Document, page: PageId) -> (Pt, Pt) {
    let spec = ecad_model::document::sheet::sheet_of(doc, page);
    let k = unit_scale(doc.settings().length_unit);
    (Pt::new(0.0, 0.0), Pt::new(f64::from(spec.width) * k, f64::from(spec.height) * k))
}

/// The sheet windows of `page` in model coordinates: (bottom-left, top-right) per sheet, side by
/// side as Print Book lays them.
pub fn sheet_windows_of(doc: &Document, page: PageId, reports: Option<&ReportModels>) -> Vec<(Pt, Pt)> {
    let spec = ecad_model::document::sheet::sheet_of(doc, page);
    let k = unit_scale(doc.settings().length_unit);
    let (w, h) = (f64::from(spec.width), f64::from(spec.height));
    (0..sheets_of(doc, page, reports))
        .map(|i| {
            let x0 = (w + SHEET_GAP) * i as f64;
            (Pt::new(x0 * k, 0.0), Pt::new((x0 + w) * k, h * k))
        })
        .collect()
}

/// How many generated values in `pages` are `?` (Print Book's warning line).
pub fn flagged(doc: &Document, pages: &BTreeSet<PageId>, reports: Option<&ReportModels>) -> usize {
    pages
        .iter()
        .map(|p| match kind_of(doc, *p) {
            Some(GenKind::Report) => {
                let listed = doc.pages().get(p).and_then(|p| p.kind.report()).and_then(|id| reports?.listed(doc, id));
                listed.map_or(0, |l| l.table.flagged())
            }
            _ => 0,
        })
        .sum()
}

/// How many sheets contents page `page` prints on at `per` rows a sheet: a line for every page of the book, its own
/// lines included (worked out in a few passes, as its own sheets add lines); another contents page counts as one.
fn contents_sheets(doc: &Document, page: PageId, reports: Option<&ReportModels>, per: usize) -> usize {
    let others: usize = doc
        .page_order()
        .iter()
        .filter(|p| **p != page)
        .map(|p| if kind_of(doc, *p) == Some(GenKind::Contents) { 1 } else { sheets_of(doc, *p, reports) })
        .sum();
    let mut own = 1;
    for _ in 0..8 {
        let next = (others + own).div_ceil(per.max(1)).max(1);
        if next == own {
            break;
        }
        own = next;
    }
    own
}
