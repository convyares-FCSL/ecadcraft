//! The I/O test sheet: one row per channel to test it by, with a box to tick and a place for initials and date, printed as
//! the generated page `iotest` and written as a list of the release.
//!
//! # Semantics
//! - Slots are in the I/O list's order under their nodes ([`crate::plc::iolist::slots_in_order`]); the channels of a slot are in
//!   address order, its inputs before its outputs, and one with no address is last.
//! - What a row says is the I/O list's own ([`Row`]). Nothing a person writes on the sheet is stored.
//! - `plc.test.spares` off leaves out the channels that are spare or marked not used, and a slot with no other.
//! - A slot with a channel of a value has a column for each of [`POINTS`]; a digital channel of it has nothing to write there.
//! - The rows are made once for each build of the report models ([`Kept::groups`]), when a page or a list asks for them.
//!
//! Drawing the sheets is ecad-engine's (`plc::draw::sheets`).

use ecad_model::objects::plc::Direction;
use ecad_model::objects::report::ChannelColumn;
use ecad_model::{DeviceId, Document};
use std::collections::BTreeMap;

use crate::defaults::unlisted;
use crate::language::{Language, Prints};
use crate::plc::iolist::{self, Row};
use crate::plc::kept::Plc;
use crate::plc::sheets::{Seg, heads_node, pack_rows};
use crate::plc::{ChannelState, SlotData, signals};
use crate::reports::kept::ReportModels;
use crate::reports::{Cell, ReportColumn as _, Table};

/// Said when every channel is spare and the spares are left out.
pub const NO_CHANNELS: &str = "No channels to test.";
/// The points of its range an analogue channel is tested at.
pub const POINTS: [&str; 3] = ["0 %", "50 %", "100 %"];
/// The heading of the signatures at the end, and their columns.
pub const SIGNATURES: &str = "Signatures";
pub const SIGN_COLUMNS: [(&str, f64); 4] = [("", 60.0), ("Name", 120.0), ("Signature", 150.0), ("Date", 60.0)];
/// Who signs, as the libraries of `doc` say.
pub fn signed_by(doc: &Document) -> Vec<&str> {
    unlisted::parts(doc, &unlisted::SIGNED_BY)
}
/// The height of a line to sign on, in rows of one line.
pub fn sign_row(doc: &Document) -> f64 {
    crate::defaults::number(doc, &crate::defaults::plc::SIGN_ROW)
}

/// A column of the test sheet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TestColumn {
    /// One the I/O list has too.
    Io(ChannelColumn),
    /// The end device it drives or is driven by.
    Device,
    /// What was read at this place of [`POINTS`].
    Point(usize),
    /// The box to tick.
    Tested,
    Initials,
    Date,
}

/// Every column, in the page's order, with its width on A3 in millimetres.
const COLUMNS: [(TestColumn, f64); 14] = [
    (TestColumn::Io(ChannelColumn::Address), 28.0),
    (TestColumn::Io(ChannelColumn::PlcVariable), 52.0),
    (TestColumn::Io(ChannelColumn::Description), 56.0),
    (TestColumn::Device, 44.0),
    (TestColumn::Io(ChannelColumn::Terminal), 32.0),
    (TestColumn::Io(ChannelColumn::Wire), 20.0),
    (TestColumn::Io(ChannelColumn::Signal), 26.0),
    (TestColumn::Io(ChannelColumn::SafeState), 24.0),
    (TestColumn::Point(0), 17.0),
    (TestColumn::Point(1), 17.0),
    (TestColumn::Point(2), 17.0),
    (TestColumn::Tested, 15.0),
    (TestColumn::Initials, 18.0),
    (TestColumn::Date, 24.0),
];

impl TestColumn {
    /// Its English heading.
    fn heading(self) -> &'static str {
        match self {
            TestColumn::Io(c) => c.header(),
            TestColumn::Device => "Device",
            TestColumn::Point(i) => POINTS.get(i).copied().unwrap_or_default(),
            TestColumn::Tested => "Tested",
            TestColumn::Initials => "Initials",
            TestColumn::Date => "Date",
        }
    }

    /// Its heading as `doc` shows it.
    pub fn shown(self, doc: &Document) -> String {
        match self {
            TestColumn::Io(c) => iolist::named(c, doc).unwrap_or_else(|| Language::of(doc).say(c.header()).to_string()),
            other => Language::of(doc).say(other.heading()).to_string(),
        }
    }

    /// What it says of channel `r`; nothing in one to write in.
    fn text(self, r: &Row, lang: Language) -> String {
        match self {
            // A channel that goes both ways has both.
            TestColumn::Io(ChannelColumn::Address) => [&r.address, &r.address_out].into_iter().flatten().cloned().collect::<Vec<_>>().join(" / "),
            TestColumn::Io(ChannelColumn::Terminal) => iolist::pins_words(&r.pins),
            TestColumn::Io(c) => iolist::text(c, r, lang),
            TestColumn::Device => signals::drives_words(&r.targets),
            // A digital channel is on or off.
            TestColumn::Point(_) if !r.has_range() => "\u{2013}".to_string(),
            TestColumn::Point(_) | TestColumn::Tested | TestColumn::Initials | TestColumn::Date => String::new(),
        }
    }
}

/// One slot's part of the sheet.
#[derive(Debug, Clone, PartialEq)]
pub struct Group {
    pub slot: DeviceId,
    pub rows: Vec<Row>,
    /// Its columns with their widths on A3.
    pub columns: Vec<(TestColumn, f64)>,
    /// Each row's printed lines, a list for each column.
    pub lines: Vec<Vec<Vec<String>>>,
    /// The least height of a row, room to write by hand, in rows of one line.
    least: f64,
}

impl Group {
    /// How high row `i` is, in rows of one line.
    pub fn height(&self, i: usize) -> f64 {
        let lines = self.lines.get(i).and_then(|l| l.iter().map(Vec::len).max()).unwrap_or(1);
        iolist::row_height(lines).max(self.least)
    }
}

/// What is laid out for a drawing area of one width, made when first asked for and kept with the report models.
#[derive(Debug)]
struct PerWidth<T>(std::sync::Mutex<BTreeMap<u32, std::sync::Arc<T>>>);

impl<T> Default for PerWidth<T> {
    fn default() -> Self {
        PerWidth(std::sync::Mutex::default())
    }
}

impl<T> Clone for PerWidth<T> {
    /// Empty: the copy makes its own.
    fn clone(&self) -> Self {
        PerWidth::default()
    }
}

impl<T> PerWidth<T> {
    /// What `make` makes for an area `scale` as wide as A3's.
    fn get(&self, scale: f64, make: impl FnOnce() -> T) -> std::sync::Arc<T> {
        let key = (scale * 10_000.0).round() as u32;
        let kept = || self.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(made) = kept().get(&key) {
            return made.clone();
        }
        let made = std::sync::Arc::new(make());
        kept().insert(key, made.clone());
        made
    }
}

/// The sheet's slots and rows as they are kept with the report models, for each width asked for.
#[derive(Debug, Clone, Default)]
pub struct Kept(PerWidth<Vec<Group>>);

impl Kept {
    /// The I/O test sheet's slots and rows on a drawing area `scale` as wide as A3's.
    pub fn groups(&self, doc: &Document, plc: &Plc, scale: f64) -> std::sync::Arc<Vec<Group>> {
        let scale = scale.min(1.0);
        self.0.get(scale, || groups(doc, plc, scale))
    }
}

/// Where channel `r` stands among its slot's: inputs, then outputs, by the numbers of the address.
fn order(r: &Row) -> (bool, bool, Vec<u64>, u32) {
    let out = r.signal.as_ref().is_some_and(|s| s.direction() == Direction::Output);
    let address = r.address.as_deref().or(r.address_out.as_deref());
    let numbers = address.unwrap_or_default().split(|c: char| !c.is_ascii_digit()).filter_map(|n| n.parse().ok()).collect();
    (out, address.is_none(), numbers, r.index)
}

/// The columns of a slot whose channels are `rows`: the points of a range only where one has a value; its descriptions take
/// the width of those left out.
fn columns_of(rows: &[Row]) -> Vec<(TestColumn, f64)> {
    let valued = rows.iter().any(Row::has_range);
    let said = |c: TestColumn| valued || !matches!(c, TestColumn::Point(_));
    let spare: f64 = COLUMNS.iter().filter(|(c, _)| !said(*c)).map(|(_, w)| w).sum();
    let wide = |c: TestColumn, w: f64| if c == TestColumn::Io(ChannelColumn::Description) { w + spare } else { w };
    COLUMNS.iter().filter(|(c, _)| said(*c)).map(|(c, w)| (*c, wide(*c, *w))).collect()
}

/// How wide a column to write in is on a narrow sheet, against its width on A3.
const NARROW_WRITE_IN: f64 = 0.7;

/// `columns` with the widths the texts of `rows` need on a drawing area `scale` as wide as A3's; one to write in is
/// narrowed ([`NARROW_WRITE_IN`]).
fn fitted(doc: &Document, rows: &[Row], columns: Vec<(TestColumn, f64)>, scale: f64) -> Vec<(TestColumn, f64)> {
    use crate::pages::generated::{A3_AREA, fitted_widths, width_for};
    let lang = Language::of(doc);
    let need = |(c, w): &(TestColumn, f64)| match c {
        TestColumn::Io(_) | TestColumn::Device => {
            let texts = rows.iter().map(|r| c.text(r, lang).chars().count());
            width_for(texts.fold(c.shown(doc).chars().count(), usize::max))
        }
        TestColumn::Point(_) | TestColumn::Tested | TestColumn::Initials | TestColumn::Date => w * NARROW_WRITE_IN,
    };
    let needs: Vec<f64> = columns.iter().map(need).collect();
    columns.into_iter().map(|(c, _)| c).zip(fitted_widths(&needs, A3_AREA * scale).into_iter().map(|w| w / scale)).collect()
}

/// The slots of the test sheet with their rows, in order, on a drawing area `scale` as wide as A3's (at most 1).
pub(crate) fn groups(doc: &Document, plc: &Plc, scale: f64) -> Vec<Group> {
    let lang = Language::of(doc);
    let spares = ecad_model::registry::resolve(doc, &crate::defaults::plc::TEST_SPARES, ecad_model::registry::Scope::project()).flag();
    let least = crate::defaults::number(doc, &crate::defaults::plc::LEAST_ROW);
    let mut out = Vec::new();
    for slot in iolist::slots_in_order(plc) {
        let mut rows = iolist::rows_of(doc, plc, slot);
        rows.retain(|r| spares || !matches!(r.state, ChannelState::Spare | ChannelState::NotUsed));
        if rows.is_empty() {
            continue;
        }
        rows.sort_by_cached_key(order);
        let mut columns = columns_of(&rows);
        if scale < 1.0 {
            columns = fitted(doc, &rows, columns, scale);
        }
        let cell = |r: &Row, (c, w): &(TestColumn, f64)| crate::pages::generated::whole_lines(&c.text(r, lang), *w * scale);
        let lines = rows.iter().map(|r| columns.iter().map(|c| cell(r, c)).collect()).collect();
        out.push(Group { slot: slot.id, rows, columns, lines, least });
    }
    out
}

/// The slots of `groups`, for the headings.
pub fn slots<'a>(plc: &'a Plc, groups: &[Group]) -> Vec<&'a SlotData> {
    groups.iter().filter_map(|g| plc.slots.get(&g.slot)).collect()
}

/// The height of the signatures' lines, one for each who signs, in rows of one line.
pub fn signatures_height(doc: &Document) -> f64 {
    sign_row(doc) * signed_by(doc).len() as f64
}

/// The sheets at `per` lines a sheet ([`crate::pages::generated::rows_per_sheet`]), the lines to sign on `sign` high together
/// ([`signatures_height`]). The group after the last slot's is the signatures, one row that is never split.
pub fn pack(plc: &Plc, groups: &[Group], per: usize, sign: f64) -> Vec<Vec<Seg>> {
    if groups.is_empty() {
        return vec![Vec::new()];
    }
    let slots = slots(plc, groups);
    let mut rows: Vec<Vec<f64>> = groups.iter().map(|g| (0..g.rows.len()).map(|i| g.height(i)).collect()).collect();
    rows.push(vec![1.0 + sign]);
    let head = |g: usize, first: bool| match g {
        g if g >= slots.len() => 1.0,
        g if heads_node(&slots, g, first) => 3.0,
        _ => 2.0,
    };
    pack_rows(&rows, head, 1.0, per.max(4) as f64)
}

/// The release's list, `None` when the sheet has no channel: the columns to write in are there and empty.
pub(crate) fn csv_table(doc: &Document, reports: &ReportModels) -> Option<Table> {
    let groups = reports.test_sheet.groups(doc, &reports.plc, 1.0);
    if groups.is_empty() {
        return None;
    }
    let lang = Language::of(doc);
    let mut headers = vec!["Node", "Slot", "Slot tag"];
    let mut names: Vec<Option<String>> = vec![None; headers.len()];
    headers.extend(COLUMNS.iter().map(|(c, _)| c.heading()));
    names.extend(COLUMNS.iter().map(|(c, _)| match c {
        TestColumn::Io(c) => iolist::named(*c, doc),
        _ => None,
    }));
    let mut rows = Vec::new();
    for r in groups.iter().flat_map(|g| &g.rows) {
        let mut cells = vec![r.node.clone().unwrap_or_default(), r.slot_number.map(|s| s.to_string()).unwrap_or_default(), r.slot_tag.clone()];
        cells.extend(COLUMNS.iter().map(|(c, _)| c.text(r, lang)));
        rows.push(cells.into_iter().map(Cell::ok).collect());
    }
    Some(Table { names, headers, rows, units: Vec::new() }.with_counts(&["Slot"]))
}
