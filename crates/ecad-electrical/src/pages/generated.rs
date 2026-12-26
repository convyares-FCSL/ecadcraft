//! Generated pages: a page whose content ECAD draws from the project
//! (cover, contents, revision list, BOM by location; the terminal plan and the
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
use ecad_model::objects::bom::Section;
use ecad_model::objects::devices::GapItem;
use ecad_model::objects::fields::FieldId;
use std::collections::BTreeSet;

use ecad_model::document::book::{self, Book};
use ecad_model::document::sheet::unit_scale;
use ecad_model::naming::web::WebAddress;
use ecad_model::{Document, Op, PageId, Pt};

use crate::locations::designations::Aspect;
use crate::reports::Group;
use crate::reports::kept::ReportModels;
use crate::terminal_strips::accessories::Acc;
use crate::terminal_strips::strip_model::{bridge, on_clamp};

/// The reserved layer of generated content (`ecad.generated`), locked.
pub const LAYER: &str = "ECAD-GENERATED";
/// Gap between the sheets of one page, in millimetres.
pub const SHEET_GAP: f64 = 50.0;
/// The column widths are for an A3 drawing area this wide.
pub const A3_AREA: f64 = 390.0;

/// `ecad.table-row`: a report table's row height, millimetres (the `[layout]` value
/// `page.report.row_height` in `pages.toml`).
pub fn row_mm() -> f64 {
    crate::defaults::data::DATA.layout("page.report.row_height")
}

/// `ecad.table-header`: a report table's header height, millimetres (`page.report.header_height`).
pub fn header_mm() -> f64 {
    crate::defaults::data::DATA.layout("page.report.header_height")
}

/// Rows a sheet of `page` holds under a report table's header: as many as fit in its drawing area ([`area`]),
/// between its frame's top and its title block, so a taller block moves rows to the next sheet. At least 2.
pub fn rows_per_sheet(doc: &Document, page: PageId) -> usize {
    use ecad_model::document::sheet;
    let m = sheet::margins_of(doc, page);
    let top = f64::from(sheet::sheet_of(doc, page).height) - m.top - 5.0;
    let bottom = m.bottom + sheet::keep_out(doc, page) + 5.0;
    let n = ((top - bottom - header_mm()) / row_mm()).floor();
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

/// How many sheets the BOM-by-location table needs at `per` rows a sheet.
pub fn bom_sheets(o: &ReportModels, per: usize) -> usize {
    o.bom_sheets(per)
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
        GenKind::Revisions | GenKind::BomLocation | GenKind::Cables | GenKind::CableTypes | GenKind::Fuses | GenKind::Report | GenKind::WireTypes => {
            true
        }
        GenKind::Cover | GenKind::Contents | GenKind::IoList | GenKind::IoTest | GenKind::Network | GenKind::PlcNodes => false,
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
        // The ruled form counts its laid rows (headers per group, wrapped tags); the list, its kept counts.
        Some(GenKind::BomLocation) if crate::reports::bom::PageView::of(doc).form == crate::defaults::bom::PageForm::Ruled => {
            return Laid::of(doc, page, GenKind::BomLocation, reports).sheets.len().max(1);
        }
        Some(GenKind::BomLocation) => return reports.map_or(1, |o| bom_sheets(o, per)),
        // A graphic page counts its strips' kept graphic sheets.
        Some(GenKind::TerminalBlocks) if crate::terminal_strips::pages::style_of(doc, page) == crate::terminal_strips::pages::Style::Graphic => {
            return reports.map_or(1, |o| crate::terminal_strips::pages::sheets(doc, page, o));
        }
        Some(GenKind::TerminalBlocks) => return reports.map_or(1, |o| terminal_block_sheets(doc, page, o)),
        // The cable lists count their lines: a long text wraps onto more of them (the cable list from its kept rows).
        Some(GenKind::Cables) => return reports.map_or(1, |o| (cable_list_lines(doc, o) + 1).div_ceil(ruled_rows(per))),
        Some(GenKind::CableTypes) => return Laid::of(doc, page, GenKind::CableTypes, reports).sheets.len().max(1),
        // Slots packed on sheets, from the kept row counts.
        Some(GenKind::IoList) => {
            let sheets = |o: &ReportModels| match o.plc.io_fitted(doc, narrow(doc, page)) {
                Some(f) => crate::plc::sheets::io_pack(&o.plc, per, Some(&f)).len().max(1),
                None => o.plc.iolist_sheets(per),
            };
            return reports.map_or(1, sheets);
        }
        Some(GenKind::IoTest) => {
            return reports.map_or(1, |o| crate::plc::testsheet::pack(&o.plc, &o.plc.test_groups(doc, narrow(doc, page)), per).len().max(1));
        }
        Some(GenKind::Network) => return crate::devices::network_page::sheets_of(doc, page),
        // Nodes packed on sheets, from the kept slot counts.
        Some(GenKind::PlcNodes) => return reports.map_or(1, |o| crate::plc::sheets::node_sheets(doc, page, &o.plc)),
        Some(GenKind::Fuses) => crate::reports::fuses::rows(doc).len(),
        Some(GenKind::Report) => return Laid::shared(doc, page, GenKind::Report, reports).sheets.len().max(1),
        Some(GenKind::WireTypes) => return Laid::of(doc, page, GenKind::WireTypes, reports).sheets.len().max(1),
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

/// `Page 900 is generated (BOM by location). Draw on another page, or add one after it with +.`
pub(crate) fn refusal_words(doc: &Document, page: PageId, kind: GenKind) -> String {
    format!("Page {} is generated ({}). Draw on another page, or add one after it with +.", book::page_number(doc, page), kind.title())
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
    (cols.iter().map(|c| (c.shown(doc), c.width)).collect(), rows)
}

/// A generated page's column: its heading in English, the field it shows (whose display name, Settings ▸ Checks, heads
/// it when a level gave one) and its A3 width.
#[derive(Debug, Clone, Copy)]
struct Col {
    heading: &'static str,
    field: Option<FieldId>,
    width: f64,
}

impl Col {
    /// A column that shows no field of its own.
    const fn new(heading: &'static str, width: f64) -> Col {
        Col { heading, field: None, width }
    }

    /// A column headed by `field`'s name.
    const fn of(field: FieldId, width: f64) -> Col {
        Col { heading: field.label(), field: Some(field), width }
    }

    /// Its heading as `doc` shows it: the name a level gave its field, else its own in the drawing language.
    fn shown(&self, doc: &Document) -> String {
        let named = self.field.and_then(|f| crate::required_fields::name_of(doc, f));
        named.unwrap_or_else(|| Language::of(doc).say(self.heading).to_string())
    }
}

/// The columns `(heading, width)` names, showing no field.
fn plain(cols: &[(&'static str, f64)]) -> Vec<Col> {
    cols.iter().map(|(h, w)| Col::new(h, *w)).collect()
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
                row(c)
            })
            .collect()
    };
    (cols, rows)
}

/// The Issued cell of a revision row: `Rev A` once issued.
fn issued_cell(lang: Language, r: &crate::releases::revisions::Revision) -> String {
    if r.issued { lang.said(&Sentence::new("Rev {rev}").with("rev", r.rev())) } else { String::new() }
}

/// The BOM's last group: what has nothing bought, so nothing to order, named as its Checks row is.
const NO_PART: &str = "No part chosen";

/// The heading of the BOM's group for what is cut or used up, after everything else that is bought.
const CONSUMABLES: &str = "Consumables";

/// The heading of the BOM's group for the project's wires and cables.
const WIRES_AND_CABLES: &str = "Wires and cables";

/// The heading of a BOM group: `key`, or for the Consumables their name and the location's (`Consumables, +CP1`).
fn bom_heading(lang: Language, section: Section, key: Option<String>) -> String {
    match (section, key) {
        (Section::Consumables, Some(k)) => format!("{}, {k}", lang.say(CONSUMABLES)),
        (Section::Consumables, None) => lang.say(CONSUMABLES).to_string(),
        (Section::WiresAndCables, _) => lang.say(WIRES_AND_CABLES).to_string(),
        (Section::Parts, k) => k.unwrap_or_else(|| MISSING.into()),
    }
}

/// About how many millimetres a character of the report table text takes, for wrapping a long list of tags.
const TABLE_CHAR_MM: f64 = 1.45;

/// About how many characters a line of a report table column `width` mm wide holds.
fn chars_in(width: f64) -> usize {
    ((width - 2.0) / TABLE_CHAR_MM).floor().max(4.0) as usize
}

/// The BOM list's column widths: item, tags, description, quantity, order, manufacturer and part number, with the
/// supplier's part number beside them (`article`) or not.
fn list_columns(article: bool) -> [f64; 7] {
    if article { [12.0, 46.0, 84.0, 19.0, 52.0, 50.0, 77.0] } else { [12.0, 56.0, 98.0, 19.0, 55.0, 62.0, 88.0] }
}

/// The lines under a BOM list row's description that say its cuts, none for a part not cut from a stock length.
pub(crate) fn list_cut_lines(article: bool, r: &crate::reports::BomRow) -> Vec<String> {
    let [_, _, description, ..] = list_columns(article);
    cut_lines(r, description)
}

/// The cuts of row `r` as lines of a column `width` mm wide.
fn cut_lines(r: &crate::reports::BomRow, width: f64) -> Vec<String> {
    r.stock.as_ref().map(|s| wrap_list(&s.cuts_text(), chars_in(width))).unwrap_or_default()
}

/// Where the tags of BOM row `r` go: to its part's datasheet, when it has one.
fn datasheet(r: &crate::reports::BomRow) -> Option<Goes> {
    let [datasheet, _] = r.web_addresses();
    datasheet.map(Goes::Web)
}

/// The BOM list's Tags column.
const BOM_TAGS_COLUMN: usize = 1;

/// The ruled BOM page: per group (`bom.page.group`) its heading, then a ruled table with its own header row; one row
/// per part with every tag that uses it (`bom.page.tags` may consolidate runs), a long list of tags, or the cuts of a
/// part bought by its stock length, wrapping onto more lines in its cell. The Consumables have a heading of their own. Its columns are the project's list, in its order (`bom.page.columns`: Item, the row's number, then a drawing pack's Tag,
/// Description, Manufacturer, Manufacturer Part No, Supplier, Article number, Qty, Order qty and Unit built in; Part type, Location and
/// Function can be added).
fn ruled_bom(doc: &Document, o: &ReportModels, pv: crate::reports::bom::PageView) -> (Vec<Col>, Vec<TRow>) {
    use crate::defaults::bom::{PageColumn as C, PageGroup, PageTags};
    let mut cols: Vec<Col> = pv.columns.iter().map(|c| Col { heading: c.heading(), field: c.field(), width: c.width().unwrap_or(0.0) }).collect();
    let fixed: f64 = cols.iter().map(|c| c.width).sum();
    if let Some(d) = pv.columns.iter().position(|c| *c == C::Description).and_then(|i| cols.get_mut(i)) {
        d.width = (A3_AREA - fixed).max(40.0);
    }
    let lang = Language::of(doc);
    let names: Vec<String> = cols.iter().map(|c| c.shown(doc)).collect();
    let ruled = |cells: Vec<String>, header: bool, continues: bool| TRow {
        cells,
        heading: false,
        marks: Marks { ruled: true, header, continues, ..Marks::default() },
    };
    // A group's heading: its code, then ` - ` and its description when the list has one.
    let heading = |key: &Option<String>| -> Option<String> {
        let k = key.as_ref()?;
        let described = match pv.group {
            PageGroup::Location => described(doc, Aspect::Location, k),
            PageGroup::Function => described(doc, Aspect::Function, k),
            PageGroup::None | PageGroup::Type => None,
        };
        Some(described.map_or_else(|| k.clone(), |d| format!("{k} - {d}")))
    };
    let q = |v: &Option<String>| v.clone().unwrap_or_else(|| MISSING.into());
    // The tag cell's lines wrap at its width; they go in its column.
    let tag_at = pv.columns.iter().position(|c| *c == C::Tag);
    let tag_width = tag_at.and_then(|i| cols.get(i)).map_or(50.0, |c| c.width);
    let per_line = chars_in(tag_width);
    let said_at = pv.columns.iter().position(|c| *c == C::Description);
    let said_width = said_at.and_then(|i| cols.get(i)).map_or(40.0, |c| c.width);
    let mut rows: Vec<TRow> = Vec::new();
    let mut last: Option<(Section, Option<String>)> = None;
    for (item, (key, r)) in (1..).zip(o.page_rows(doc, &pv)) {
        let group = (r.section, key);
        if last.as_ref() != Some(&group) {
            let headed = pv.group != PageGroup::None || r.section != Section::Parts;
            if headed {
                let at = heading(&group.1).or_else(|| (pv.group == PageGroup::Location).then(|| MISSING.to_string()));
                rows.push(TRow { cells: vec![bom_heading(lang, r.section, at)], heading: true, ..TRow::default() });
            }
            if headed || last.is_none() {
                rows.push(ruled(names.clone(), true, false));
            }
            last = Some(group);
        }
        let tags = crate::reports::bom::tag_runs(&r.tags, pv.tags == PageTags::Runs);
        let lines = if tag_at.is_some() { wrap_list(&tags, per_line) } else { vec![tags] };
        let (qty, unit) = if r.no_qty() { (String::new(), String::new()) } else { (r.qty.to_string(), lang.said(&r.unit_said())) };
        let cell = |c: C| -> String {
            match c {
                C::Item => item.to_string(),
                C::Tag => lines.first().cloned().unwrap_or_default(),
                C::Description => lang.said(&r.description_shown()),
                C::PartType => lang.said(&r.part_type_said()),
                C::Manufacturer => q(&r.manufacturer),
                C::ManufacturerPartNo => q(&r.manufacturer_part_no),
                C::Supplier => r.supplier.as_ref().map_or("", crate::reports::Agreed::text).to_string(),
                C::SupplierPartNo => r.article.as_ref().map_or("", crate::reports::Agreed::text).to_string(),
                C::Qty => qty.clone(),
                C::Order => lang.said(&r.order_printed()),
                C::Unit => unit.clone(),
                C::Location => r.location.clone().unwrap_or_default(),
                C::Function => {
                    let mut fs: Vec<String> = r.devices.iter().filter_map(|c| crate::locations::resolve_function(doc, *c).value).collect();
                    fs.dedup();
                    fs.join(", ")
                }
            }
        };
        let cells: Vec<String> = pv.columns.iter().map(|c| cell(*c)).collect();
        let cuts = cut_lines(&r, said_width);
        // The lines under the row's own: the rest of its tags, and its cuts under its description.
        let under = lines.len().saturating_sub(1).max(cuts.len());
        let goes: Vec<(usize, Goes)> = tag_at.into_iter().filter_map(|c| Some((c, datasheet(&r)?))).collect();
        let line = |cells: Vec<String>, continues: bool| {
            let mut row = ruled(cells, false, continues);
            row.marks.goes.clone_from(&goes);
            row
        };
        rows.push(line(cells, under > 0));
        for k in 0..under {
            let mut cells = vec![String::new(); names.len()];
            for (at, text) in [(tag_at, lines.get(k + 1)), (said_at, cuts.get(k))] {
                if let (Some(c), Some(text)) = (at.and_then(|i| cells.get_mut(i)), text) {
                    c.clone_from(text);
                }
            }
            rows.push(line(cells, k + 1 < under));
        }
    }
    let unbought = o.unbought(doc);
    if !unbought.is_empty() {
        rows.push(TRow { cells: vec![lang.say(NO_PART).into()], heading: true, ..TRow::default() });
        rows.push(ruled(names.clone(), true, false));
    }
    for (tag, what) in unbought {
        let cell = |c: &C| match c {
            C::Tag => tag.clone(),
            C::Description => lang.said(&what),
            _ => String::new(),
        };
        rows.push(ruled(pv.columns.iter().map(cell).collect(), false, false));
    }
    if rows.is_empty() {
        rows.push(ruled(names.clone(), true, false));
        let mut cells = vec![String::new(); names.len()];
        if let Some(c) = pv.columns.iter().position(|c| *c == C::Description).and_then(|i| cells.get_mut(i)) {
            lang.say("No devices yet.").clone_into(c);
        }
        rows.push(ruled(cells, false, false));
    }
    (cols, rows)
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
                    sheet_numbers(doc, &b, *p, reports).into_iter().enumerate().map(move |(sheet, n)| {
                        // Its number and its title both go to the sheet.
                        let to = Goes::Page { page: *p, sheet, at: None };
                        let marks = Marks { goes: vec![(0, to.clone()), (3, to)], ..Marks::default() };
                        TRow { cells: vec![n, rev.clone(), date.clone(), title.clone(), path.clone()], heading: false, marks }
                    })
                })
                .collect();
            (plain(&[("Page", 25.0), ("Rev", 15.0), ("Date", 30.0), ("Title", 190.0), ("Folder", 130.0)]), rows)
        }
        GenKind::Revisions => {
            let issued = crate::releases::revisions::issued(doc);
            let rows = if issued.is_empty() {
                vec![row(vec![String::new(), String::new(), lang.say("No revisions issued yet.").into()])]
            } else {
                issued
                    .iter()
                    .map(|r| {
                        let mut c: Vec<String> = r.fields.iter().take(6).cloned().collect();
                        c.push(issued_cell(lang, r));
                        row(c)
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
        GenKind::BomLocation => {
            let pv = crate::reports::bom::PageView::of(doc);
            if pv.form == crate::defaults::bom::PageForm::Ruled
                && let Some(o) = reports
            {
                return ruled_bom(doc, o, pv);
            }
            // A Supplier Part No column when `bom.column.supplier_part_no` is on (the
            // others narrower, still 390 mm), Qty with its unit, nested lines indented.
            let article = reports.is_some_and(|o| o.view.article);
            // The item number first, then the tag, the description, its quantity (right
            // aligned, [`BOM_QTY_COLUMN`]), manufacturer and part number.
            let [item, tags, description, qty, order, manufacturer, number] = list_columns(article);
            let mut cols = vec![
                Col::new("Item", item),
                Col::new("Tags", tags),
                Col::of(FieldId::PartDescription, description),
                Col::of(FieldId::PartQuantity, qty),
                Col::new(crate::defaults::bom::ORDER_QTY, order),
                Col::of(FieldId::PartMaker, manufacturer),
                Col::of(FieldId::ManufacturerPartNo, number),
            ];
            if article {
                cols.push(Col::of(FieldId::PartOrderCode, 50.0));
            }
            let Some(o) = reports else { return (cols, Vec::new()) };
            let mut rows = Vec::new();
            let mut last: Option<(Section, Option<String>)> = None;
            let q = |v: &Option<String>| v.clone().unwrap_or_else(|| MISSING.into());
            for (item, (key, r)) in (1..).zip(o.page_rows(doc, &pv)) {
                let group = (r.section, key);
                if last.as_ref() != Some(&group) {
                    let at = if r.consumable() { Some(q(&r.location)) } else { r.location.clone() };
                    rows.push(TRow { cells: vec![bom_heading(lang, r.section, at)], heading: true, ..TRow::default() });
                    last = Some(group);
                }
                // A part listed under each device has no order of its own there.
                let order = if o.view.nested { String::new() } else { lang.said(&r.order_printed()) };
                let mut cells = vec![
                    item.to_string(),
                    r.tags.join(", "),
                    lang.said(&r.description_shown()),
                    r.qty_text(),
                    order,
                    q(&r.manufacturer),
                    q(&r.manufacturer_part_no),
                ];
                if article {
                    cells.push(r.article.as_ref().map_or("", crate::reports::Agreed::text).to_string());
                }
                let goes = datasheet(&r).map(|g| (BOM_TAGS_COLUMN, g)).into_iter().collect();
                rows.push(TRow { cells, heading: false, marks: Marks { goes, ..Marks::default() } });
                rows.extend(list_cut_lines(article, &r).into_iter().map(|line| row(vec![String::new(), String::new(), line])));
            }
            let unbought = o.unbought(doc);
            if !unbought.is_empty() {
                rows.push(TRow { cells: vec![lang.say(NO_PART).into()], heading: true, ..TRow::default() });
            }
            rows.extend(unbought.into_iter().map(|(tag, what)| row(vec![String::new(), tag, lang.said(&what)])));
            if rows.is_empty() {
                rows.push(row(vec![String::new(), String::new(), lang.say("No devices yet.").into()]));
            }
            (cols, rows)
        }
        // Drawn by `terminal_block_rows`.
        GenKind::TerminalBlocks => (plain(&TERMINAL_BLOCK_COLUMNS), Vec::new()),
        // Drawn by `crate::plc::sheets`.
        GenKind::PlcNodes | GenKind::IoList | GenKind::IoTest => (Vec::new(), Vec::new()),
        // Drawn by `crate::devices::network_page`.
        GenKind::Network => (Vec::new(), Vec::new()),
        GenKind::CableTypes => cable_type_list(doc),
        GenKind::Fuses => {
            let supplier = crate::defaults::bom::lists_supplier(doc);
            let widths = if supplier { [12.0, 25.0, 70.0, 50.0, 25.0, 35.0, 50.0] } else { [15.0, 30.0, 90.0, 70.0, 25.0, 45.0, 60.0] };
            let [item, fuse, description, kind, rating, manufacturer, number] = widths;
            let mut cols = vec![
                Col::new("Item", item),
                Col::new("Fuse", fuse),
                Col::of(FieldId::DeviceDescription, description),
                Col::new("Device type", kind),
                Col::new("Rating", rating),
                Col::of(FieldId::PartMaker, manufacturer),
                Col::of(FieldId::ManufacturerPartNo, number),
            ];
            if supplier {
                cols.extend([Col::of(FieldId::PartSupplier, 45.0), Col::of(FieldId::PartOrderCode, 45.0), Col::new("Location", 33.0)]);
            } else {
                cols.push(Col::new("Location", 50.0));
            }
            let mut rows: Vec<TRow> = crate::reports::fuses::rows(doc)
                .into_iter()
                .zip(1..)
                .map(|(r, i): (crate::reports::fuses::FuseRow, usize)| {
                    let mut cells = vec![i.to_string(), r.fuse, r.supplies, r.kind, r.rating, r.manufacturer, r.manufacturer_part_no];
                    if supplier {
                        cells.extend([r.supplier, r.supplier_part]);
                    }
                    cells.push(r.location);
                    row(cells)
                })
                .collect();
            if rows.is_empty() {
                rows.push(row(vec![String::new(), lang.say("No fuses yet.").into()]));
            }
            (cols, rows)
        }
        GenKind::Cables => cable_list(doc, reports),
        // Laid out by its page, which names it ([`report_rows`]).
        GenKind::Report => (Vec::new(), Vec::new()),
        GenKind::WireTypes => wire_type_list(doc, reports),
    }
}

/// Column widths on A3 from each column's own width, Description taking what is left (at least 40 mm).
fn list_widths<C: Copy>(columns: &[C], width: impl Fn(C) -> Option<f64>) -> Vec<f64> {
    let fixed: f64 = columns.iter().filter_map(|c| width(*c)).sum();
    columns.iter().map(|c| width(*c).unwrap_or_else(|| (A3_AREA - fixed).max(40.0))).collect()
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

/// The items of `text`, separated by `, `, in a column `width` wide as lines that are never cut: an item goes on in the
/// next line only when it is longer than a whole one.
pub(crate) fn whole_items(text: &str, width: f64) -> Vec<String> {
    let per = ((width - 2.0) / TABLE_CHAR_MM).floor().max(4.0) as usize;
    wrap_list(text, per).into_iter().flat_map(|line| if line.chars().count() > per + 1 { whole_lines(&line, width) } else { vec![line] }).collect()
}

/// A cell's laid lines: wrapped at its column's width when it `wraps` and is wider, else itself.
fn cell_lines(cell: &str, width: f64, wraps: bool) -> Vec<String> {
    let per = ((width - 2.0) / TABLE_CHAR_MM).floor().max(4.0) as usize;
    if wraps && cell != MISSING && cell.chars().count() > per { wrap_words(cell, per) } else { vec![cell.to_string()] }
}

/// One list row as laid lines: a cell wider than its column (`wraps`) goes on in the same column on the rows below,
/// each row but the last marked as carried on.
fn wrapped_rows(cells: Vec<String>, widths: &[f64], wraps: &[bool]) -> Vec<TRow> {
    let lines: Vec<Vec<String>> = cells.iter().zip(widths).zip(wraps).map(|((c, w), wrap)| cell_lines(c, *w, *wrap)).collect();
    let n = lines.iter().map(Vec::len).max().unwrap_or(1).max(1);
    (0..n)
        .map(|i| TRow {
            cells: lines.iter().map(|l| l.get(i).cloned().unwrap_or_default()).collect(),
            heading: false,
            marks: Marks { continues: i + 1 < n, ..Marks::default() },
        })
        .collect()
}

/// The description of the location or function shown as `designation`, if it has one.
fn described(doc: &Document, a: Aspect, designation: &str) -> Option<String> {
    crate::language::description(doc, a, &crate::locations::designations::find(doc, a, designation)?.key)
}

/// A location value as the lists print it: each location's full designation, then ` - ` and its description when the location
/// list has one (`+CP1 - Control panel`); a cable reaching several prints each, comma separated.
fn described_locations(doc: &Document, value: &str) -> String {
    value
        .split(", ")
        .map(|code| match described(doc, Aspect::Location, code) {
            Some(d) => format!("{code} - {d}"),
            None => code.to_string(),
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// The cable list's columns (`bom.cables.columns`), their A3 widths and whether each wraps.
struct CableListLayout {
    columns: Vec<crate::defaults::bom::CableListColumn>,
    widths: Vec<f64>,
    wraps: Vec<bool>,
}

impl CableListLayout {
    fn of(doc: &Document) -> Self {
        use crate::defaults::bom::CableListColumn as C;
        let columns = crate::defaults::bom::cable_list_columns(doc);
        let widths = list_widths(&columns, C::width);
        let wraps = columns.iter().map(|c| c.wraps()).collect();
        CableListLayout { columns, widths, wraps }
    }

    /// Cable row `r`'s cells, in the columns' order.
    fn cells(&self, doc: &Document, r: &crate::reports::CableRow) -> Vec<String> {
        use crate::defaults::bom::CableListColumn as C;
        let q = |v: &Option<String>| v.clone().unwrap_or_else(|| MISSING.into());
        let blank = |v: &Option<String>| v.clone().unwrap_or_default();
        let ends = |l: &Option<String>, d: &[String], planned: &Option<String>| {
            // A cable no core of which ends at a device shows the ends it was planned with.
            if l.is_none() && d.is_empty() {
                return planned.clone().unwrap_or_default();
            }
            let mut v: Vec<String> = l.iter().cloned().collect();
            v.extend(d.iter().cloned());
            v.join(" ")
        };
        // A location end: its location when a core reaches a device, else its planned end; `?` when its cores reach a
        // device with none.
        let location = |l: &Option<String>, planned: &Option<String>| match (l, planned) {
            (Some(l), _) => described_locations(doc, l),
            (None, Some(p)) if r.from_devices.is_empty() && r.to_devices.is_empty() => {
                p.split(' ').map(|w| described_locations(doc, w)).collect::<Vec<_>>().join(" ")
            }
            (None, _) => MISSING.into(),
        };
        let cell = |c: C| -> String {
            match c {
                C::Tag => q(&r.tag),
                C::Type => q(&r.kind),
                C::Description => blank(&r.description),
                C::Manufacturer => blank(&r.manufacturer),
                C::ManufacturerPartNo => blank(&r.manufacturer_part_no),
                C::Supplier => crate::cables::supplier_of(doc, r.cable).0,
                C::SupplierPartNo => crate::cables::supplier_of(doc, r.cable).1,
                C::Cores => r.core_total().to_string(),
                C::Used => r.count.used().to_string(),
                // Its cores less the used ones; nothing to count from when the core count is unknown.
                C::Spare => r.count.offer.as_ref().map(|o| o.len().saturating_sub(r.count.used()).to_string()).unwrap_or_default(),
                C::From => ends(&r.from_location, &r.from_devices, &r.planned[0]),
                C::To => ends(&r.to_location, &r.to_devices, &r.planned[1]),
                C::FromLocation => location(&r.from_location, &r.planned[0]),
                C::ToLocation => location(&r.to_location, &r.planned[1]),
                C::Length => blank(&r.length),
            }
        };
        self.columns.iter().map(|c| cell(*c)).collect()
    }

    /// How many lines cable row `r` takes.
    fn lines(&self, doc: &Document, r: &crate::reports::CableRow) -> usize {
        let cells = self.cells(doc, r);
        cells.iter().zip(&self.widths).zip(&self.wraps).map(|((c, w), wrap)| cell_lines(c, *w, *wrap).len()).max().unwrap_or(1).max(1)
    }
}

/// How many lines the cable list lays: each cable's, from the kept rows in no order (no sort), at least one.
fn cable_list_lines(doc: &Document, o: &ReportModels) -> usize {
    let layout = CableListLayout::of(doc);
    o.cables_unordered().map(|r| layout.lines(doc, r)).sum::<usize>().max(1)
}

/// The cable list, ruled: one row per cable in the project's columns and order (`bom.cables.columns`); a long text wraps
/// in its column.
fn cable_list(doc: &Document, reports: Option<&ReportModels>) -> (Vec<Col>, Vec<TRow>) {
    use crate::defaults::bom::CableListColumn as C;
    let layout = CableListLayout::of(doc);
    let cols: Vec<Col> = layout.columns.iter().zip(&layout.widths).map(|(c, w)| Col { heading: c.heading(), field: c.field(), width: *w }).collect();
    let Some(o) = reports else { return (cols, Vec::new()) };
    let mut rows: Vec<TRow> = Vec::new();
    for r in o.cables() {
        rows.extend(wrapped_rows(layout.cells(doc, r), &layout.widths, &layout.wraps));
    }
    if rows.is_empty() {
        let mut cells = vec![String::new(); cols.len()];
        if let Some(c) = layout.columns.iter().position(|c| *c == C::Description).and_then(|i| cells.get_mut(i)) {
            Language::of(doc).say("No cables yet.").clone_into(c);
        }
        rows.push(TRow { cells, ..TRow::default() });
    }
    for r in &mut rows {
        r.marks.ruled = true;
    }
    let names = cols.iter().map(|c| c.shown(doc)).collect();
    rows.insert(0, TRow { cells: names, heading: false, marks: Marks { ruled: true, header: true, ..Marks::default() } });
    (cols, rows)
}

/// The cable-type list: one row per cable type in the project's columns and order (`bom.cable_types.columns`).
fn cable_type_list(doc: &Document) -> (Vec<Col>, Vec<TRow>) {
    use crate::defaults::bom::CableTypeColumn as C;
    let columns = crate::defaults::bom::cable_type_columns(doc);
    let widths = list_widths(&columns, C::width);
    let wraps: Vec<bool> = columns.iter().map(|c| c.wraps()).collect();
    let cols: Vec<Col> = columns.iter().zip(&widths).map(|(c, w)| Col { heading: c.heading(), field: c.field(), width: *w }).collect();
    let lang = Language::of(doc);
    let mut rows: Vec<TRow> = Vec::new();
    for r in crate::reports::cable_types::rows(doc) {
        let cell = |c: C| -> String {
            match c {
                C::Type => r.cable_type.clone().unwrap_or_else(|| lang.say("(no type)").into()),
                C::Description => r.description.clone(),
                C::Manufacturer => r.manufacturer.clone(),
                C::ManufacturerPartNo => r.manufacturer_part_no.clone(),
                C::Supplier => r.supplier.clone(),
                C::SupplierPartNo => r.supplier_part.clone(),
                C::UsedLength => lang.said(&r.used_length()),
                C::Cables => r.cables.to_string(),
            }
        };
        rows.extend(wrapped_rows(columns.iter().map(|c| cell(*c)).collect(), &widths, &wraps));
    }
    if rows.is_empty() {
        let mut cells = vec![String::new(); cols.len()];
        if let Some(c) = cells.first_mut() {
            Language::of(doc).say("No cables yet.").clone_into(c);
        }
        rows.push(TRow { cells, ..TRow::default() });
    }
    (cols, rows)
}

/// How much wider than its own width a report's column is drawn at most, where its columns do not fill the page.
const WIDEST: f64 = 2.0;

/// The widths a report's columns are drawn at on A3: one with no width of its own takes what the others leave; with none such
/// they share the page, each at most [`WIDEST`] its own.
fn report_widths(own: &[Option<f64>]) -> Vec<f64> {
    let widths = list_widths(own, |w| w);
    let scale = (A3_AREA / widths.iter().sum::<f64>().max(1.0)).min(WIDEST);
    widths.iter().map(|w| w * scale).collect()
}

/// The columns and rows of report page `page`: its rows, on more lines where a text is long, under the report's headings.
fn report_rows(doc: &Document, page: PageId, o: &ReportModels) -> (Vec<(String, f64)>, Vec<TRow>) {
    let lang = Language::of(doc);
    let said = |text: &str| TRow { cells: vec![lang.say(text).to_string()], marks: Marks { spans: Some(0), ..Marks::default() }, ..TRow::default() };
    let Some(l) = doc.pages().get(&page).and_then(|p| p.kind.report()).and_then(|id| o.listed(doc, id)) else {
        return (vec![(String::new(), A3_AREA)], vec![said("The report this page shows is no longer in the project.")]);
    };
    let drawn = &l.drawn;
    let widths = report_widths(&drawn.widths);
    let name = |i: usize| if l.table.named(i) { l.table.heading(i).to_string() } else { lang.say(l.table.heading(i)).to_string() };
    let cols: Vec<(String, f64)> = widths.iter().enumerate().map(|(i, w)| (name(i), *w)).collect();
    // A ruled table has its header row under each heading, or at its top.
    let header = || TRow {
        cells: cols.iter().map(|(name, _)| name.clone()).collect(),
        marks: Marks { ruled: true, header: true, ..Marks::default() },
        ..TRow::default()
    };
    let mut headings = l.headings.iter().peekable();
    let mut rows = Vec::with_capacity(l.table.rows.len() + l.headings.len());
    if drawn.ruled && l.headings.is_empty() {
        rows.push(header());
    }
    for (i, r) in l.table.rows.iter().enumerate() {
        if let Some((_, h)) = headings.next_if(|(at, _)| *at == i) {
            rows.push(TRow { cells: vec![lang.cell(h)], heading: true, ..TRow::default() });
            rows.extend(drawn.ruled.then(header));
        }
        let lines = wrapped_rows(r.iter().map(|c| lang.cell(c)).collect(), &widths, &drawn.wraps);
        rows.extend(lines.into_iter().map(|row| TRow { marks: Marks { ruled: drawn.ruled, ..row.marks }, ..row }));
    }
    if l.table.rows.is_empty() {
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

/// The wire-type list: one row per wire type, size and colour ([`crate::reports::wire_types`]).
fn wire_type_list(doc: &Document, reports: Option<&ReportModels>) -> (Vec<Col>, Vec<TRow>) {
    use crate::reports::ReportColumn;
    use crate::reports::wire_types::{WireTypeColumn as C, rows as types};
    let columns = <C as ecad_model::Word>::ALL;
    let widths = list_widths(columns, C::width);
    let wraps: Vec<bool> = columns.iter().map(|c| c.wraps()).collect();
    let cols = columns.iter().zip(&widths).map(|(c, w)| Col { heading: c.header(), field: c.field(), width: *w }).collect();
    let listed = reports.map(|o| types(doc, o.wires_unordered())).unwrap_or_default();
    let lang = Language::of(doc);
    let cells = |r| columns.iter().map(|c| lang.cell(&c.cell(r))).collect();
    let mut rows: Vec<TRow> = listed.iter().flat_map(|r| wrapped_rows(cells(r), &widths, &wraps)).collect();
    if rows.is_empty() {
        rows.push(TRow { cells: vec![Language::of(doc).say("No wires yet.").into()], ..TRow::default() });
    }
    (cols, rows)
}

/// The BOM page's Qty column, drawn right aligned.
pub const BOM_QTY_COLUMN: usize = 3;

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
                    rows.push(TRow { cells, heading: false, marks: Marks { spans, ..Marks::default() } });
                    last_cable = [None, None];
                    continue;
                }
            };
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
                rows.push(TRow { cells, heading: false, marks });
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
        let more = row.marks.continues;
        let carried = Marks { ruled: row.marks.ruled, cables: row.marks.cables.iter().map(|(c, _)| (*c, false)).collect(), ..Marks::default() };
        let mut marks = Some(row.marks);
        for i in 0..n {
            let mut m = marks.take().unwrap_or_else(|| carried.clone());
            m.continues = more || i + 1 < n;
            out.push(TRow { cells: lines.iter().map(|l| l.get(i).cloned().unwrap_or_default()).collect(), heading: false, marks: m });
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
            GenKind::BomLocation if ruled => Breaks::BetweenGroups { lead: 3 },
            GenKind::BomLocation => Breaks::TOGETHER,
            GenKind::Report if report_new_sheets(doc, page, reports) => Breaks::EveryHeading(&[]),
            GenKind::Report if ruled => Breaks::BetweenGroups { lead: 3 },
            GenKind::Report => Breaks::TOGETHER,
            _ => Breaks::Anywhere,
        };
        let sheets = paginate_with(&heads, breaks, if ruled { ruled_rows(per) } else { per });
        if kind == GenKind::TerminalBlocks {
            name_carried_cables(Language::of(doc), &mut rows, &sheets);
        }
        Laid { cols, rows, sheets }
    }
}

/// Whether each heading of the report `page` shows starts a sheet.
fn report_new_sheets(doc: &Document, page: PageId, reports: Option<&ReportModels>) -> bool {
    let id = doc.pages().get(&page).and_then(|p| p.kind.report());
    id.zip(reports).and_then(|(id, o)| o.listed(doc, id)).is_some_and(|l| l.new_sheets)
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
            Some(GenKind::BomLocation) => reports.map_or(0, |o| o.bom_table(Group::Location).flagged()),
            Some(GenKind::Cables) => reports.map_or(0, |o| o.cable_table().flagged()),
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
