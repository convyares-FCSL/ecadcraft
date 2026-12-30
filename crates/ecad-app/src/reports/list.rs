//! Devices ▸ Parts list and Devices ▸ Purchase list: the project's parts with how many of each (the BOM), or the purchase list, one row per part. Each is
//! its ready-made report shown over the whole project, under one line (which list, how it is grouped, its columns, its page).
//!
//! Each other report is its workspace's own table (Terminals, PLC, Wiring), put in the book with
//! that workspace's Add to project. [`REPORTS`] still names them for Properties and for the page
//! the parts list makes.
//!
//! **Update map.** Nothing of its own; the hosted window keeps its own.

use crate::checks::column::Checked as _;
use ecad_electrical::checks::About;
use ecad_electrical::commands::input::TextOrNumber;
use ecad_electrical::reports::bom::PartField;
use ecad_electrical::reports::commands::bom::{BoughtBy, Rows};
use ecad_electrical::reports::kept::{Listed, ReportModels, RowsOf};
use ecad_electrical::reports::{BomRow, ReportColumn as _};
use ecad_model::objects::report::{self, Choices, ColumnWord, ListColumn as _, PartColumn, SortLine};
use ecad_model::{BomGroupId, Document, ReportId, Word as _};
use ecad_text_macros::{en, tr};
use ecad_widgets::pick::{Own, PickItem, PickList};
use ecad_widgets::prim::Tone;
use ecad_widgets::table::{Cell, Changed, Column, ColumnId, GroupHead, Holds, Landing, Table, TableSource, Width};
use eframe::egui;

use crate::reports::panel::{GROUP, Tab};
use crate::reports::to_page::{Aspect, ColumnNames, ListPage, OnScreen, Pages, Whose};
use crate::shell::ribbon::Greyed;

/// One report: its name, what it reads, what else it exports, and the Reports tab that previews it (`None`: the PLC tab is its preview).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Report {
    pub name: &'static str,
    pub reads: &'static str,
    pub exports: &'static str,
    pub tab: Option<Tab>,
}

/// The reports there are today.
pub(crate) const REPORTS: [Report; 5] = [
    Report { name: "Parts list", reads: "Devices, part sets", exports: "CSV", tab: Some(Tab::Bom) },
    Report { name: "Terminal plans", reads: "Terminals, cables", exports: "CSV", tab: Some(Tab::TerminalBlocks) },
    Report { name: "Cable list", reads: "Cables, cores", exports: "CSV", tab: Some(Tab::Cables) },
    Report { name: "PLC node overview", reads: "PLC slots, channels", exports: crate::reports::report::DASH, tab: None },
    Report { name: "Wire list", reads: "Wires", exports: "CSV", tab: Some(Tab::Wires) },
];

pub(crate) const REPORT: ColumnId = ColumnId(0);
pub(crate) const READS: ColumnId = ColumnId(1);
pub(crate) const LAYOUT: ColumnId = ColumnId(3);
pub(crate) const IN_BOOK: ColumnId = ColumnId(4);
pub(crate) const GENERATED: ColumnId = ColumnId(5);
pub(crate) const EXPORTS: ColumnId = ColumnId(6);

/// The list as a table source.
#[derive(Debug)]
pub struct ListSource {
    cols: Vec<Column>,
    keys: Vec<usize>,
}

impl Default for ListSource {
    fn default() -> Self {
        Self {
            cols: vec![
                Column::read(REPORT.0, en!("reports.list.report"), Width::Initial(230.0)).holds(Holds::Item),
                Column::read(READS.0, en!("reports.detail.reads"), Width::Initial(180.0)),
                Column::read(LAYOUT.0, en!("reports.detail.layout"), Width::Initial(160.0)),
                Column::read(IN_BOOK.0, en!("reports.detail.in_the_book"), Width::Initial(180.0)),
                Column::read(GENERATED.0, en!("reports.list.last_generated"), Width::Initial(500.0)),
                Column::read(EXPORTS.0, en!("reports.list.also_exports"), Width::Remainder),
            ],
            keys: (0..REPORTS.len()).collect(),
        }
    }
}

impl TableSource for ListSource {
    type Key = usize;
    fn columns(&self) -> &[Column] {
        &self.cols
    }
    fn keys(&self) -> &[usize] {
        &self.keys
    }
    fn cell(&self, key: usize, col: ColumnId) -> Cell {
        let Some(r) = REPORTS.get(key) else { return Cell::Empty };
        match col {
            REPORT => Cell::Text(crate::text::label(r.name).into()),
            READS => Cell::read(crate::text::label(r.reads)),
            EXPORTS => Cell::read(r.exports),
            GENERATED => Cell::Badge(tr!("reports.list.on_demand").into(), Tone::Neutral),
            _ => Cell::read(crate::reports::report::DASH),
        }
    }
}

/// The Reports tab's list.
#[derive(Debug)]
pub struct ReportsList {
    pub source: ListSource,
    pub table: Table<usize>,
    /// The report picked last frame: a new pick sets Reports' tab; otherwise the list follows
    /// the tab (Show plan, a report opened from elsewhere).
    last: Option<usize>,
    /// The table of Devices ▸ Parts list and Devices ▸ Purchase list.
    pub parts: PartsTable,
}

impl Default for ReportsList {
    fn default() -> Self {
        let mut table = Table::new("ecad.lists.reports", "reports");
        table.toolbar = false;
        let source = ListSource::default();
        table.update(&source, Changed::All);
        table.selection.set([0]);
        Self { source, table, last: Some(0), parts: PartsTable::default() }
    }
}

impl ReportsList {
    /// The selected report.
    pub fn selected(&self) -> Option<&'static Report> {
        let k = self.table.selection.cursor().or_else(|| self.table.selection.keys().iter().next().copied())?;
        REPORTS.get(k)
    }
}

/// A BOM row's Order qty as the parts list shows and sets it.
#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct RowOrder {
    /// The row, when an order can be kept for it.
    row: Option<ecad_model::objects::bom::BomRowId>,
    /// The order as it is now.
    text: String,
    /// The Qty the order was typed for, when the row's is another one now.
    typed_for: Option<String>,
    /// Whether a person typed it.
    typed: bool,
    /// The list its cell opens.
    list: PickList,
    /// How its part is bought, where that is said on the row; none for wire and cable, which are bought by their types.
    bought: Option<RowBought>,
}

/// How the part of a BOM row is bought, as its Unit and Pack size show and set it.
#[derive(Debug, Clone, PartialEq)]
struct RowBought {
    by: BoughtBy,
    /// Its Qty is a length.
    metres: bool,
    /// The sizes of its packs; blank when it is not bought by the pack.
    packs: String,
}

impl RowBought {
    fn of(r: &BomRow) -> Option<RowBought> {
        if r.section == ecad_model::objects::bom::Section::WiresAndCables {
            return None;
        }
        let metres = r.metres || r.stock.is_some();
        let packs = r.pack_size.to_string();
        let by = match (packs.is_empty(), metres) {
            (false, _) => BoughtBy::Pack,
            (true, true) => BoughtBy::Metres,
            (true, false) => BoughtBy::Each,
        };
        Some(RowBought { by, metres, packs })
    }

    /// What the Unit cell says.
    fn unit(&self) -> String {
        let count = crate::text::label(if self.metres { "m" } else { ecad_electrical::reports::EACH });
        match self.by {
            BoughtBy::Pack if self.metres => tr!("reports.list.by_the_pack_of", unit = count.to_string()),
            BoughtBy::Pack => tr!("reports.list.by_the_pack").into(),
            BoughtBy::Each | BoughtBy::Metres => count.to_string(),
        }
    }

    /// What the Unit cell offers. By the pack asks how many are in one.
    fn units(&self) -> PickList {
        let item = |by: BoughtBy, text: &str| PickItem { text: text.to_string(), value: by.word().to_string(), ..PickItem::default() };
        PickList {
            items: vec![item(BoughtBy::Each, crate::text::label(ecad_electrical::reports::EACH)), item(BoughtBy::Metres, crate::text::label("m"))],
            own: Some(Own { label: tr!("reports.list.by_the_pack").into(), ask: tr!("reports.list.how_many_in_a_pack").into() }),
            find: tr!("reports.list.how_many_in_a_pack").into(),
            typed: Some(if self.by == BoughtBy::Pack { self.packs.clone() } else { self.by.word().to_string() }),
            ..PickList::default()
        }
    }
}

impl RowOrder {
    /// The order of row `r`; none for a line `nested` under its device.
    pub(crate) fn of(r: &ecad_electrical::reports::BomRow, nested: bool) -> RowOrder {
        if nested {
            return RowOrder::default();
        }
        let item = |text: String, value: String| PickItem { text, value, ..PickItem::default() };
        // A size is picked by its own words, which a changed Qty leaves as they are.
        let mut items: Vec<_> = r.order_choices().into_iter().map(|(choice, words)| item(words, choice.text(r.metres))).collect();
        if r.order.is_some() {
            items.push(item(tr!("reports.list.order_as_worked_out").into(), String::new()));
        }
        let text = r.order_text();
        RowOrder {
            row: r.id.clone(),
            typed_for: r.order_changed().map(|o| o.typed_for.map_or_else(|| crate::reports::report::DASH.to_string(), |q| q.to_string())),
            typed: r.own_order().is_some(),
            bought: RowBought::of(r).filter(|_| r.id.is_some()),
            list: PickList {
                items,
                own: Some(Own { label: tr!("reports.list.order_own").into(), ask: tr!("reports.list.order_find").into() }),
                find: tr!("reports.list.order_find").into(),
                typed: Some(r.order_choice().map_or_else(|| text.clone(), |c| c.text(r.metres))),
                ..PickList::default()
            },
            text,
        }
    }
}

/// The command that sets the Order qty of `rows` to `text`; blank clears it.
fn order_line(rows: Rows, text: &str) -> Option<String> {
    use ecad_electrical::reports::commands::bom::{Bomorder, BomorderParams};
    let order = Some((!text.trim().is_empty()).then(|| TextOrNumber::Text(text.trim().to_string())));
    ecad_engine::commands::line::<Bomorder>(&BomorderParams { row: rows, order }).ok()
}

/// The command that says how the parts of `rows` are bought.
fn bought_line(rows: Rows, by: BoughtBy, packs: Option<&str>) -> Option<String> {
    use ecad_electrical::reports::commands::bom::{Bought, BoughtParams};
    let pack_size = packs.map(|p| TextOrNumber::Text(p.trim().to_string()));
    ecad_engine::commands::line::<Bought>(&BoughtParams { row: rows, by, pack_size }).ok()
}

/// The parts list's rows as a table source: the report's own cells, a `?` cell as a warning badge, and the Order qty picked
/// or typed in place; on the purchase list, the part's own fields typed too.
#[derive(Debug, Default)]
pub struct PartsSource {
    /// Each row's order, and the columns of the Qty and the Order qty.
    orders: Vec<RowOrder>,
    /// The web addresses of each row's part.
    web: Vec<crate::shell::web::Addresses>,
    /// The part each row is of, on the purchase list, where a field typed is written wherever the part is used: its number and
    /// manufacturer (blank: none). None for a row with no part number.
    parts: Vec<Option<(String, String)>>,
    /// What each column writes.
    fields: Vec<Option<PartField>>,
    qty_col: Option<usize>,
    order_col: Option<usize>,
    unit_col: Option<usize>,
    pack_col: Option<usize>,
    item_col: Option<usize>,
    /// The headings the rows are under, in order, and which of them each row is under.
    heads: Vec<Head>,
    under: Vec<Option<usize>>,
    /// The groups a person named, for a row's menu.
    own: OwnOrder,
    /// Rows can be dragged: they are shown in the order a person gives them.
    drags: bool,
    writable: bool,
    cols: Vec<Column>,
    rows: Vec<Vec<ecad_electrical::reports::Cell>>,
    /// The unit of each column's numbers.
    units: Vec<Option<&'static str>>,
    keys: Vec<usize>,
    /// What each row counts.
    about: Vec<Vec<About>>,
    checks: crate::checks::column::RowChecks,
}

impl crate::checks::column::Checked for PartsSource {
    crate::checks::column::kept!();
    fn about(&self, key: usize) -> Vec<About> {
        self.about.get(key).cloned().unwrap_or_default()
    }
}

/// The column the rows are grouped by. It is none of those shown: the headings say it, so no column moves.
const UNDER: ColumnId = ColumnId(901);

/// A heading of the list.
#[derive(Debug, Clone, PartialEq, Default)]
struct Head {
    text: String,
    /// The group a person named, when it is one.
    group: Option<BomGroupId>,
}

impl Head {
    fn new(cell: &ecad_electrical::reports::Cell) -> Head {
        // The words of the program are said in the language shown; a person's are as typed.
        let text = if cell.said.is_some() { crate::text::label(&cell.text).to_string() } else { cell.text.clone() };
        Head { text, group: None }
    }
}

/// How the table names heading `i`: a text that sorts as the headings stand, with its words, so that one folded away is not
/// another once their order changes.
fn head_name(i: usize, head: &Head) -> String {
    format!("{i:05} {}", head.text)
}

/// The order a person gave the parts, as the lists show it.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct OwnOrder {
    /// The groups they named, in order.
    groups: Vec<(BomGroupId, String)>,
    /// There is one: a group, or a part with a place.
    on: bool,
}

impl OwnOrder {
    pub(crate) fn of(o: &ReportModels) -> OwnOrder {
        OwnOrder { groups: o.item_groups().into_iter().map(|(id, g)| (id, g.name.to_string())).collect(), on: o.has_own_order() }
    }
}

/// The command that puts `rows` at Item number `item`, or in `group` (`None`: in none).
fn place_line(rows: Rows, item: Option<u32>, group: Option<Option<String>>) -> Option<String> {
    use ecad_electrical::reports::commands::item_order::{Bomplace, BomplaceParams};
    ecad_engine::commands::line::<Bomplace>(&BomplaceParams { row: rows, item, group }).ok()
}

/// The command `p` of a group.
fn group_line(p: &ecad_electrical::reports::commands::item_order::BomgroupParams) -> Option<String> {
    ecad_engine::commands::line::<ecad_electrical::reports::commands::item_order::Bomgroup>(p).ok()
}

/// The chip that keeps the rows with a cell marked `?`.
const MARKED: &str = "Marked ?";

impl PartsSource {
    /// The part and the field of it that is typed in this cell.
    fn writes(&self, key: usize, col: ColumnId) -> Option<(&(String, String), PartField)> {
        let field = self.fields.get(usize::from(col.0)).copied().flatten().filter(|_| self.writable)?;
        Some((self.parts.get(key)?.as_ref()?, field))
    }

    /// The Item number of row `key`, as shown.
    fn item(&self, key: usize) -> &str {
        self.item_col.and_then(|c| self.rows.get(key)?.get(c)).map_or("", |c| c.text.as_str())
    }

    /// The menu of a row after its web addresses: the groups it can go to.
    fn moves(&self, key: usize) -> Vec<(Option<BomGroupId>, String)> {
        if !self.writable || self.orders.get(key).is_none_or(|o| o.row.is_none()) {
            return Vec::new();
        }
        let to = self.own.groups.iter().map(|(id, name)| (Some(*id), tr!("reports.list.move_to_group", group = name.clone())));
        let out = (None, tr!("reports.list.move_to_none").to_string());
        to.chain(self.own.on.then_some(out)).collect()
    }

    /// How the part of row `key` is bought, when it can be changed there.
    fn bought(&self, key: usize) -> Option<&RowBought> {
        self.orders.get(key)?.bought.as_ref().filter(|_| self.writable)
    }

    /// The rows among `keys` that `of` holds for, as a command names them.
    fn rows_of(&self, keys: &[usize], of: impl Fn(&RowOrder) -> bool) -> Option<Rows> {
        let mut rows: Vec<_> = keys.iter().filter_map(|k| self.orders.get(*k)).filter(|o| of(o)).filter_map(|o| o.row.clone()).collect();
        match rows.len() {
            0 => None,
            1 => rows.pop().map(Rows::One),
            _ => Some(Rows::Many(rows)),
        }
    }

    /// The command that writes what was typed in this cell; blank clears it. `picked` is the rows it is for when the column is
    /// for all of them.
    fn line(&self, key: usize, col: ColumnId, text: &str, picked: &[usize]) -> Option<String> {
        use ecad_electrical::commands::input::Said;
        use ecad_electrical::reports::commands::bom::{Partfield, PartfieldParams};
        let at = Some(usize::from(col.0));
        if at == self.item_col {
            let rows = self.rows_of(picked, |_| true)?;
            let text = text.trim();
            if text.is_empty() {
                return place_line(rows, None, Some(None));
            }
            // What is no number is refused by the command, which says why.
            return (self.item(key) != text).then(|| place_line(rows, Some(text.parse().unwrap_or(0)), None))?;
        }
        if at == self.order_col {
            return order_line(self.rows_of(picked, |_| true)?, text);
        }
        if at == self.unit_col {
            let rows = self.rows_of(picked, |o| o.bought.is_some())?;
            return match BoughtBy::parse(text) {
                Some(by) if by != BoughtBy::Pack => bought_line(rows, by, None),
                _ => bought_line(rows, BoughtBy::Pack, Some(text)),
            };
        }
        if at == self.pack_col {
            // The rows picked that are not bought by the pack have no pack size.
            let rows = self.rows_of(picked, |o| o.bought.as_ref().is_some_and(|b| b.by == BoughtBy::Pack))?;
            return (self.bought(key)?.packs != text.trim()).then(|| bought_line(rows, BoughtBy::Pack, Some(text)))?;
        }
        let ((number, manufacturer), field) = self.writes(key, col)?;
        // A cell left as it was writes nothing, a `?` least of all.
        if self.rows.get(key)?.get(usize::from(col.0))?.text == text {
            return None;
        }
        let p = PartfieldParams {
            manufacturer_part_no: number.clone(),
            manufacturer: Some(manufacturer.clone()),
            field: Said(field),
            value: Some((!text.trim().is_empty()).then(|| TextOrNumber::Text(text.trim().to_string()))),
        };
        ecad_engine::commands::line::<Partfield>(&p).ok()
    }
}

impl PartsSource {
    /// The heading the table names `group`.
    fn head(&self, group: &str) -> Option<&Head> {
        self.heads.get(group.split(' ').next()?.parse::<usize>().ok()?)
    }
}

/// The list with what its rows are under as a first column, for a file, which has no headings.
struct WithHeads<'a> {
    of: &'a PartsSource,
    cols: Vec<Column>,
}

impl TableSource for WithHeads<'_> {
    type Key = usize;
    fn columns(&self) -> &[Column] {
        &self.cols
    }
    fn keys(&self) -> &[usize] {
        &self.of.keys
    }
    fn cell(&self, key: usize, col: ColumnId) -> Cell {
        if col != UNDER {
            return self.of.cell(key, col);
        }
        let head = self.of.under.get(key).copied().flatten().and_then(|i| self.of.heads.get(i));
        Cell::read(head.map(|h| h.text.clone()).unwrap_or_default())
    }
    fn number(&self, key: usize, col: ColumnId) -> Option<(f64, &'static str)> {
        if col == UNDER { None } else { self.of.number(key, col) }
    }
}

impl TableSource for PartsSource {
    type Key = usize;
    fn columns(&self) -> &[Column] {
        &self.cols
    }
    fn keys(&self) -> &[usize] {
        &self.keys
    }
    fn cell(&self, key: usize, col: ColumnId) -> Cell {
        if col == crate::checks::column::CHECKS {
            return self.checks_cell(key);
        }
        if col == UNDER {
            return Cell::Text(self.under.get(key).copied().flatten().and_then(|i| Some(head_name(i, self.heads.get(i)?))).unwrap_or_default());
        }
        let at = Some(usize::from(col.0));
        if at == self.item_col && self.writable && self.orders.get(key).is_some_and(|o| o.row.is_some()) {
            return Cell::Input(self.item(key).to_string());
        }
        if let Some(b) = self.bought(key) {
            if at == self.unit_col {
                return Cell::Input(b.unit());
            }
            if at == self.pack_col {
                return if b.by == BoughtBy::Pack { Cell::Input(b.packs.clone()) } else { Cell::NotApplicable };
            }
        }
        if let Some(o) = self.orders.get(key) {
            if at == self.order_col && o.row.is_some() && self.writable {
                return Cell::Input(o.text.clone());
            }
            // The order's own cell is typed in, so the Qty beside it says that it changed.
            if at == self.qty_col
                && let (Some(was), Some(now)) = (&o.typed_for, self.rows.get(key).and_then(|r| r.get(usize::from(col.0))))
            {
                return Cell::Badge(tr!("reports.list.qty_was", now = now.text.clone(), was = was.clone()), Tone::Warning);
            }
        }
        match self.rows.get(key).and_then(|r| r.get(usize::from(col.0))) {
            Some(c) if c.not_applicable => Cell::NotApplicable,
            Some(c) if self.writes(key, col).is_some() => Cell::Input(c.text.clone()),
            Some(c) if c.flag.is_some() => Cell::Badge(c.text.clone(), Tone::Warning),
            // The unit is a word of the program, not of the part.
            Some(c) if at == self.unit_col => Cell::read(crate::text::label(&c.text)),
            Some(c) if col.0 == 0 => Cell::Text(c.text.clone()),
            Some(c) => Cell::read(c.text.clone()),
            None => Cell::Empty,
        }
    }
    fn tip(&self, key: usize, col: ColumnId) -> Option<String> {
        let at = Some(usize::from(col.0));
        // A field typed in has no mark of its own, so its tip says why it reads `?`.
        if self.writes(key, col).is_some() {
            return self.rows.get(key)?.get(usize::from(col.0))?.flag.clone();
        }
        let o = self.orders.get(key)?;
        if at == self.qty_col {
            return o.typed_for.as_ref().map(|was| tr!("reports.list.order_typed_for", was = was.clone()));
        }
        if at != self.order_col {
            return None;
        }
        Some(match (&o.row, o.typed) {
            (None, _) => tr!("reports.list.order_needs_a_name").to_string(),
            (_, true) => tr!("reports.list.order_typed").to_string(),
            (_, false) => tr!("reports.list.order_worked_out").to_string(),
        })
    }
    fn number(&self, key: usize, col: ColumnId) -> Option<(f64, &'static str)> {
        let at = usize::from(col.0);
        ecad_electrical::reports::number_in(self.units.get(at).copied().flatten(), &self.rows.get(key)?.get(at)?.text)
    }
    fn has_row_menu(&self) -> bool {
        true
    }
    fn row_menu(&self, key: usize) -> Vec<ecad_widgets::table::MenuItem> {
        let to = self.moves(key).into_iter().map(|(_, label)| ecad_widgets::table::MenuItem { label, greyed: None, key: None });
        crate::shell::web::menu(self.web.get(key)).into_iter().chain(to).collect()
    }
    fn group_levels(&self, _: ColumnId, group: &str) -> Vec<String> {
        if group.is_empty() { Vec::new() } else { vec![group.to_string()] }
    }
    fn group_head(&self, group: &str, count: usize) -> Option<GroupHead> {
        let title = self.head(group)?.text.clone();
        Some(GroupHead { title, words: String::new(), right: tr!("wires.rating.n_row", n = count as u64) })
    }
    fn empty_groups(&self, _: ColumnId) -> Vec<String> {
        self.heads.iter().enumerate().filter(|(_, h)| h.group.is_some()).map(|(i, h)| head_name(i, h)).collect()
    }
    fn heading_menu(&self, group: &str) -> Vec<ecad_widgets::table::MenuItem> {
        let Some(id) = self.head(group).and_then(|h| h.group).filter(|_| self.writable) else { return Vec::new() };
        let at = self.own.groups.iter().position(|(g, _)| *g == id).unwrap_or_default();
        let greyed = |when: bool, why: &str| when.then(|| why.to_string());
        let item = |label: &str, greyed| ecad_widgets::table::MenuItem { label: label.to_string(), greyed, key: None };
        vec![
            item(tr!("reports.list.rename_group"), None),
            item(tr!("reports.list.group_up"), greyed(at == 0, tr!("reports.list.group_is_first"))),
            item(tr!("reports.list.group_down"), greyed(at + 1 == self.own.groups.len(), tr!("reports.list.group_is_last"))),
            item(tr!("reports.list.delete_group"), None),
        ]
    }
    fn drop_onto(&self, key: usize, onto: Option<usize>) -> Landing {
        match onto {
            _ if !self.drags || self.orders.get(key).is_none_or(|o| o.row.is_none()) => Landing::Nowhere(String::new()),
            Some(k) if k != key && !self.item(k).is_empty() => Landing::There(tr!("reports.list.becomes_item", item = self.item(k).to_string())),
            _ => Landing::Nowhere(String::new()),
        }
    }
    fn drop_into(&self, key: usize, group: &str) -> Option<Landing> {
        Some(match self.head(group) {
            Some(h) if self.drags && self.orders.get(key).is_some_and(|o| o.row.is_some()) => Landing::There(if h.group.is_some() {
                tr!("reports.list.move_to_group", group = h.text.clone())
            } else {
                tr!("reports.list.move_to_none").to_string()
            }),
            _ => Landing::Nowhere(String::new()),
        })
    }
    fn matches(&self, key: usize, query: &str) -> Option<bool> {
        // What a row is listed under is searched as its columns are.
        let head = self.heads.get(self.under.get(key).copied().flatten()?)?;
        head.text.to_lowercase().contains(query).then_some(true)
    }
    fn is_for_all_picked(&self, col: ColumnId) -> bool {
        let at = Some(usize::from(col.0));
        at == self.pack_col || at == self.item_col
    }
    fn picks(&self, key: usize, col: ColumnId) -> PickList {
        if Some(usize::from(col.0)) == self.unit_col {
            return self.bought(key).map(RowBought::units).unwrap_or_default();
        }
        self.orders.get(key).map(|o| o.list.clone()).unwrap_or_default()
    }
    fn chips(&self) -> &[&'static str] {
        const CHIPS: &[&str] = &[MARKED];
        CHIPS
    }
    fn chip(&self, key: usize, _: usize) -> bool {
        self.rows.get(key).is_some_and(|r| r.iter().any(|c| c.flag.is_some()))
    }
}

/// What the parts list and the purchase list can be grouped by, in the picker's order; `None` for no headings.
pub(crate) const GROUPS: [Option<PartColumn>; 7] = [
    None,
    Some(PartColumn::ItemGroup),
    Some(PartColumn::Manufacturer),
    Some(PartColumn::Supplier),
    Some(PartColumn::Location),
    Some(PartColumn::Function),
    Some(PartColumn::DeviceType),
];

/// The table of Devices ▸ Parts list and Devices ▸ Purchase list.
#[derive(Debug)]
pub struct PartsTable {
    /// The purchase list is shown, not the parts list.
    pub purchase: bool,
    /// What each is grouped by, once a person picked it; else as its report is.
    groups: [Option<Option<PartColumn>>; 2],
    /// The pages that show each.
    pages: [Pages<PartColumn>; 2],
    /// The order a person gave the parts.
    pub(crate) own: OwnOrder,
    /// The list shown, and the columns its report has.
    pub(crate) listed: Option<Listed>,
    pub(crate) columns: Vec<report::ReportColumn<PartColumn>>,
    pub source: PartsSource,
    pub table: Table<usize>,
    /// The report copy the rows were taken at.
    seen: Option<(u64, bool)>,
    /// The loose item of the row picked: its row moves as it is edited (a tick puts it among the Consumables).
    pub(crate) picked: Option<ecad_model::LoosePartId>,
    /// The part to pick once its row is there: its Manufacturer Part No and its manufacturer.
    pub(crate) wanted: Option<(String, String)>,
    /// The row a line of a report page goes to: a row of that page.
    pub(crate) wanted_row: Option<BomRow>,
}

impl Default for PartsTable {
    fn default() -> Self {
        let mut table = Table::new("ecad.lists.parts_list", "parts");
        table.empty = tr!("reports.list.no_parts_yet_a_device_with");
        table.export_buttons = false;
        Self {
            purchase: false,
            groups: [None; 2],
            pages: Default::default(),
            own: OwnOrder::default(),
            listed: None,
            columns: Vec::new(),
            source: PartsSource::default(),
            table,
            seen: None,
            wanted: None,
            wanted_row: None,
            picked: None,
        }
    }
}

impl PartsTable {
    /// The report shown.
    pub(crate) fn report(&self) -> ReportId {
        if self.purchase { report::PURCHASE_LIST } else { report::PARTS_LIST }
    }

    /// Show the purchase list, or the parts list. Their columns differ, so neither the sort nor what was found carries over.
    pub(crate) fn show_list(&mut self, purchase: bool) {
        if self.purchase != purchase {
            self.purchase = purchase;
            self.table.reset();
        }
    }

    /// The rows shown, for a workbook.
    pub(crate) fn grid(&self) -> ecad_widgets::table::export::Grid {
        let mut grid = match self.with_heads() {
            Some(s) => self.table.grid(&s),
            None => self.table.grid(&self.source),
        };
        grid.name = self.name().to_string();
        grid
    }

    /// The rows shown, as CSV.
    pub(crate) fn csv(&self) -> String {
        match self.with_heads() {
            Some(s) => self.table.csv(&s),
            None => self.table.csv(&self.source),
        }
    }

    /// The list with its headings as a column, when it has any the columns do not say.
    fn with_heads(&self) -> Option<WithHeads<'_>> {
        let grouped = &self.listed.as_ref()?.grouped;
        if grouped.headers.is_empty() {
            return None;
        }
        let title = if grouped.named(0) { grouped.heading(0) } else { crate::text::label(grouped.heading(0)) };
        let first = Column::read(UNDER.0, title.to_string(), Width::Initial(140.0)).holds(Holds::Item).stays();
        Some(WithHeads { of: &self.source, cols: std::iter::once(first).chain(self.source.cols.iter().cloned()).collect() })
    }

    /// The name of the list shown.
    pub(crate) fn name(&self) -> &'static str {
        if self.purchase { tr!("reports.list.purchase_list") } else { tr!("reports.list.parts_list") }
    }

    /// What a person picked to group it by.
    pub(crate) fn group(&self) -> Option<Option<PartColumn>> {
        self.groups[usize::from(self.purchase)]
    }

    /// Group it by `by`.
    pub fn set_group(&mut self, by: Option<PartColumn>) {
        self.groups[usize::from(self.purchase)] = Some(by);
    }

    /// What it is grouped by.
    pub fn grouped(&self) -> Option<PartColumn> {
        self.group().unwrap_or_else(|| self.pages().usual.as_ref().and_then(|[usual, _]| usual.group.as_ref()).map(|g| g.field))
    }

    /// Whether it is grouped by supplier.
    fn by_supplier(&self) -> bool {
        self.grouped() == Some(PartColumn::Supplier)
    }

    /// What it is grouped by, and what its rows are sorted by under that, in words.
    pub(crate) fn order_words(&self, names: &crate::reports::report::Names) -> [String; 2] {
        let names = ColumnNames::of::<PartColumn>(names);
        let name = |c: PartColumn| names.name(Some(&ColumnWord::of(c)));
        let by = self.grouped().map_or_else(|| tr!("cables.editor.none").to_string(), name);
        // Unsorted, a part's row is where a person put it, else where the first of its tags is.
        let own = self.own.on || self.grouped() == Some(PartColumn::ItemGroup);
        let usual = if own { PartColumn::Item } else { PartColumn::Tags };
        let sort = self.chosen().sort.unwrap_or(SortLine { field: usual, descending: false });
        let sorted = name(sort.field);
        [by, if sort.descending { tr!("reports.to_page.reversed", column = sorted) } else { sorted }]
    }

    /// The pages that show the list.
    pub(crate) fn pages(&self) -> &Pages<PartColumn> {
        self.pages_of(self.purchase)
    }

    /// The pages that show the purchase list, or the parts list.
    pub(crate) fn pages_of(&self, purchase: bool) -> &Pages<PartColumn> {
        &self.pages[usize::from(purchase)]
    }

    /// Read the pages that show each list, when the project changed since. A page whose list names devices is the parts
    /// list's.
    pub(crate) fn sync_pages(&mut self, at: (u64, u64), doc: &Document) {
        let [parts, purchase] = &mut self.pages;
        parts.sync_of(at, doc, report::PARTS_LIST, names_devices);
        purchase.sync_of(at, doc, report::PURCHASE_LIST, |c| !names_devices(c));
    }

    /// Work the list out from `o`.
    pub(crate) fn list(&mut self, o: &ReportModels, doc: &Document) {
        self.columns = report::report(doc, self.report()).and_then(|r| PartColumn::choices(&r.lists).map(|c| c.columns.clone())).unwrap_or_default();
        self.listed = o.parts_on_screen(doc, self.report(), self.group());
    }

    /// The parts its rows are of.
    pub(crate) fn rows(&self) -> &[BomRow] {
        match self.listed.as_ref().map(|l| &l.of) {
            Some(RowsOf::Parts(_, rows)) => rows,
            _ => &[],
        }
    }

    /// What each row is listed under: the groups of a person's own with the empty ones, or the list's headings.
    fn set_heads(&mut self) {
        let mine = self.grouped() == Some(PartColumn::ItemGroup);
        let mut heads: Vec<Head> = Vec::new();
        if mine {
            heads.extend(self.own.groups.iter().map(|(id, name)| Head { text: name.clone(), group: Some(*id) }));
        }
        let mut under = Vec::new();
        if let Some(l) = &self.listed {
            let mut at = None;
            let mut starts = l.headings.iter().peekable();
            for i in 0..l.table.rows.len() {
                if let Some((_, cell)) = starts.next_if(|(first, _)| *first == i) {
                    // A heading in words of the program's own is none a person named.
                    let named = heads.iter().position(|h| h.group.is_some() && cell.said.is_none() && h.text == cell.text);
                    at = Some(named.unwrap_or_else(|| {
                        heads.push(Head::new(cell));
                        heads.len() - 1
                    }));
                }
                under.push(at);
            }
        }
        self.source.heads = heads;
        self.source.under = under;
        self.source.own = self.own.clone();
        self.source.drags = mine || (self.own.on && self.grouped().is_none());
    }

    /// The column each of the table's is.
    fn shown(&self) -> Vec<PartColumn> {
        match self.listed.as_ref().map(|l| &l.of) {
            Some(RowsOf::Parts(columns, _)) => columns.clone(),
            _ => Vec::new(),
        }
    }

    /// The command that gives its report `columns`.
    pub(crate) fn set_columns(&self, columns: Vec<report::ReportColumn<PartColumn>>) -> Option<crate::reports::panel::Out> {
        use ecad_electrical::reports::commands::report::{ReportCmd, ReportParams};
        let word = |c: report::ReportColumn<PartColumn>| report::ReportColumn { field: ColumnWord::of(c.field), heading: c.heading };
        let columns = Some(columns.into_iter().map(word).collect());
        let p = ReportParams { report: Some(self.report().hex()), columns, ..Default::default() };
        ecad_engine::commands::line::<ReportCmd>(&p).ok().map(crate::reports::panel::Out::Run)
    }

    /// What is chosen on it that a page can show.
    pub fn chosen(&self) -> OnScreen<PartColumn> {
        let shown = self.shown();
        let sort = self.table.view.sort().and_then(|(col, dir)| {
            let field = *shown.get(usize::from(col.0))?;
            Some(SortLine { field, descending: dir == ecad_widgets::table::Dir::Desc })
        });
        OnScreen { search: self.table.query.trim().to_string(), filter: Vec::new(), sort, group: self.group(), columns: None }
    }

    /// The page whose choices are nearest to the list's, and how they differ.
    pub fn differs(&self) -> Option<(&ListPage<PartColumn>, Vec<Aspect>)> {
        let (page, how) = self.pages().nearest(&self.chosen(), |a| self.group().is_some() || *a != Aspect::Group)?;
        (!how.is_empty()).then_some((page, how))
    }

    /// The picker of what it is grouped by.
    pub(crate) fn group_picker(&mut self, ui: &mut egui::Ui, names: &crate::reports::report::Names) {
        let now = self.grouped();
        let mut groups = GROUPS.to_vec();
        if !groups.contains(&now) {
            groups.push(now);
        }
        let words: Vec<String> = groups
            .iter()
            .map(|g| match g {
                None => tr!("cables.editor.none").to_string(),
                Some(PartColumn::ItemGroup) => tr!("ribbon.button.my_groups").to_string(),
                Some(c) => {
                    c.field().map_or_else(|| crate::text::label(c.header()).into(), |f| crate::reports::report::field_name(names, f)).to_string()
                }
            })
            .collect();
        let words: Vec<&str> = words.iter().map(String::as_str).collect();
        let mut at = groups.iter().position(|g| *g == now).unwrap_or(0);
        let picker = ecad_widgets::control::Select::new(&mut at, &words, tr!("reports.panel.group")).author_id(GROUP).width(150.0);
        if picker.show(ui).changed()
            && let Some(by) = groups.get(at)
        {
            self.set_group(*by);
        }
    }
}

/// What a row of the parts list counts, as its checks are looked for.
fn counted(r: &BomRow) -> Vec<About> {
    use ecad_electrical::reports::Owner;
    let of = r.entries.iter().filter_map(|(o, _)| match o {
        Owner::Device(d) => Some(About::Device(*d)),
        Owner::Enclosure(e) => Some(About::Enclosure(*e)),
        Owner::PanelItem(i) => Some(About::PanelItem(*i)),
        Owner::Gland(k, _) => Some(About::Cable(*k)),
        Owner::Ferrules(_) | Owner::Loose(_) => None,
    });
    let all: std::collections::BTreeSet<About> = of.chain(r.cables.iter().map(|k| About::Cable(*k))).collect();
    all.into_iter().collect()
}

/// How wide a column of the parts list or the purchase list is at first.
fn wide(c: PartColumn) -> f32 {
    use PartColumn as P;
    match c {
        P::Item | P::Qty => 64.0,
        P::Unit => 84.0,
        P::PackSize => 90.0,
        P::Location | P::Function => 110.0,
        P::Manufacturer | P::Supplier | P::OrderQty => 130.0,
        P::ManufacturerPartNo | P::SupplierPartNo => 160.0,
        P::Description => 260.0,
        P::Tags => 200.0,
        _ => 140.0,
    }
}

/// What a column of the parts list or the purchase list holds.
fn holds(c: PartColumn) -> Holds {
    use PartColumn as P;
    match c {
        P::Item => Holds::Item,
        P::Description => Holds::Description,
        P::Manufacturer => Holds::Manufacturer,
        P::ManufacturerPartNo => Holds::PartNo,
        P::Supplier | P::SupplierPartNo => Holds::Supplier,
        P::Location => Holds::Location,
        P::Function => Holds::Function,
        P::Qty => Holds::Quantity,
        P::Unit | P::PackSize => Holds::Unit,
        P::OrderQty => Holds::ToOrder,
        _ => Holds::Own,
    }
}

/// Whether the report `c` is of names devices: it is then a parts list, else a purchase list.
pub(crate) fn names_devices(c: &Choices<PartColumn>) -> bool {
    c.columns.iter().any(|c| matches!(c.field, PartColumn::Tags | PartColumn::TagRuns))
}

/// A line over the list that asks for one text: `Some(true)` once it is given, `Some(false)` once it is left.
fn name_line(ui: &mut egui::Ui, words: &str, does: &str, id: &str, hint: &str, text: &mut String) -> Option<bool> {
    use ecad_widgets::prim::{Button, Kind};
    ui.horizontal(|ui| {
        ui.add_space(ecad_widgets::tokens::space::S);
        ecad_widgets::prim::body(ui, words, true);
        let e = ecad_widgets::control::TextEntry::new(text, words).author_id(id).placeholder(hint).width(420.0).show(ui);
        // The line takes the keys as it opens.
        let opened = egui::Id::unique((id, "opened"));
        let frame = ui.ctx().cumulative_frame_nr();
        let last: Option<u64> = ui.data(|d| d.get_temp(opened));
        ui.data_mut(|d| d.insert_temp(opened, frame));
        if last.is_none_or(|last| last + 1 < frame) {
            e.request_focus();
        }
        let given =
            ui.add(Button::new(does).kind(Kind::Primary).small()).clicked() || (e.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)));
        let left = ui.add(Button::new(tr!("agent.undo_session.cancel")).small()).clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape));
        if given { Some(true) } else { left.then_some(false) }
    })
    .inner
}

/// The height of the lists' first line, which has the card's grip at its left.
pub(crate) const FIRST_LINE: f32 = 40.0;

/// The Parts list or the Purchase list tab: the project's parts as a table of the workspace's own. By part, Add item and
/// Export are the ribbon's; the filter, the `?` chip and Columns are in the table's own head row.
pub(crate) fn show(t: &mut crate::shell::app::App, ui: &mut egui::Ui) {
    use ecad_widgets::tokens::space;
    let head = t.page_head(Whose::Parts);
    let Some(r) = t.dialogs.reports.as_mut() else { return };
    // The lists of parts are shown here; the other reports are their workspaces' own tables.
    if r.tab != Tab::Bom {
        r.tab = Tab::Bom;
        r.strip = None;
        r.sort = None;
        r.export = None;
        r.cores_of = None;
    }
    r.list.table.selection.set([0]);
    r.list.last = Some(0);
    let mut out = None;
    if r.building {
        ecad_widgets::prim::note(ui, crate::text::label(crate::checks::panel::RUNNING), Tone::Neutral);
        return;
    }
    // The rows follow the report's copy.
    let key = (r.copies, r.writable);
    if r.list.parts.seen != Some(key) {
        let table = r.list.parts.listed.as_ref().map(|l| l.table.clone()).unwrap_or_default();
        let writable = r.writable;
        let (orders, web) = (r.orders.clone(), r.web.clone());
        let p = &mut r.list.parts;
        let named = |h: &str| table.headers.iter().position(|x| *x == h);
        p.source.order_col = named(ecad_electrical::defaults::bom::ORDER_QTY);
        p.source.qty_col = named(ecad_model::objects::fields::FieldId::PartQuantity.label());
        p.source.unit_col = named(ecad_model::objects::fields::FieldId::PartUnit.label());
        p.source.item_col = p.shown().iter().position(|c| *c == PartColumn::Item);
        p.set_heads();
        p.source.pack_col = named(ecad_model::objects::fields::FieldId::PartPack.label());
        p.source.orders = orders;
        p.source.web = web;
        p.source.writable = writable;
        let (order_col, unit_col, pack_col) = (p.source.order_col, p.source.unit_col, p.source.pack_col);
        let item_col = p.source.item_col;
        let field = |c: &PartColumn| {
            Some(match c {
                PartColumn::Manufacturer => PartField::Manufacturer,
                PartColumn::ManufacturerPartNo => PartField::ManufacturerPartNo,
                PartColumn::Supplier => PartField::Supplier,
                PartColumn::SupplierPartNo => PartField::SupplierPartNo,
                PartColumn::Description => PartField::Description,
                PartColumn::Datasheet => PartField::Datasheet,
                PartColumn::Link => PartField::Link,
                _ => return None,
            })
        };
        let holds: Vec<Holds> = p.shown().iter().map(|c| holds(*c)).collect();
        let widths: Vec<f32> = p.shown().iter().map(|c| wide(*c)).collect();
        let fields = if p.purchase { p.shown().iter().map(field).collect() } else { Vec::new() };
        // Wire and cable are bought by their types, so nothing of them is typed here.
        let part = |r: &BomRow| {
            let number = r.manufacturer_part_no.clone().filter(|_| r.section != ecad_model::objects::bom::Section::WiresAndCables)?;
            Some((number, r.manufacturer.clone().unwrap_or_default()))
        };
        p.source.parts = p.rows().iter().map(part).collect();
        p.source.about = p.rows().iter().map(counted).collect();
        p.source.checks.copied();
        p.source.fields = fields;
        let fields: Vec<bool> = p.source.fields.iter().map(|f| f.is_some() && writable).collect();
        // A designation of several levels is read to its end, the level that tells two apart.
        let location_col = named(ecad_model::objects::fields::FieldId::DeviceLocation.label());
        let longest = |i: usize| table.rows.iter().filter_map(|r| r.get(i)).map(|c| c.text.chars().count()).max().unwrap_or(0);
        let last = (0..table.headers.len()).max_by_key(|i| (holds.get(*i), *i));
        // A column whose field the project renamed is headed by that name (Settings ▸ Checks).
        p.source.cols = table
            .headers
            .iter()
            .enumerate()
            .map(|(i, h)| {
                let mut wide: f32 = widths.get(i).copied().unwrap_or(140.0);
                if Some(i) == location_col {
                    wide = wide.max((longest(i) as f32 * 9.0 + 2.0 * space::M).min(320.0));
                }
                let w = if Some(i) == last { Width::Remainder } else { Width::Initial(wide) };
                let title: std::borrow::Cow<'static, str> = if table.named(i) { table.heading(i).to_string().into() } else { (*h).into() };
                let column = if Some(i) == order_col {
                    Column::pick(i as u16, title, w).retyped()
                } else if Some(i) == unit_col && writable {
                    Column::pick(i as u16, title, w)
                } else if (writable && (Some(i) == pack_col || Some(i) == item_col)) || fields.get(i) == Some(&true) {
                    Column::set(i as u16, title, w)
                } else {
                    Column::read(i as u16, title, w)
                };
                column.holds(holds.get(i).copied().unwrap_or_default())
            })
            .collect();
        p.source.cols.push(crate::checks::column::column());
        p.source.keys = (0..table.rows.len()).collect();
        p.source.rows = table.rows;
        p.source.units = table.units;
        let headed = (!p.source.heads.is_empty()).then_some(UNDER);
        p.table.view.set_group(&p.source, headed);
        p.table.update(&p.source, Changed::All);
        p.table.row_drop = writable && p.source.drags;
        if let Some(at) = p.picked.and_then(|i| r.items.iter().position(|x| *x == Some(i))) {
            p.table.selection.set([at]);
        }
        p.seen = Some(key);
    }
    // A row asked for waits for the rows it is one of.
    let read = r.models_shown().is_some();
    let p = &mut r.list.parts;
    if let Some(part) = p.wanted.take_if(|_| read)
        && let Some(k) = p.source.parts.iter().position(|x| x.as_ref() == Some(&part))
    {
        p.table.selection.set([k]);
        p.table.reveal(&[k]);
    }
    if let Some(row) = p.wanted_row.take_if(|_| read) {
        let found: Vec<usize> = p.rows().iter().enumerate().filter(|(_, r)| r.counts_same(&row)).map(|(k, _)| k).collect();
        p.table.go_to(&p.source, &found);
    }
    // How it is grouped, its columns and its page sit over the table; the ribbon has the rest.
    let mut click = None;
    let line = egui::vec2(ui.available_width(), FIRST_LINE);
    ui.allocate_ui_with_layout(line, egui::Layout::left_to_right(egui::Align::Center), |ui| {
        ui.set_min_height(FIRST_LINE);
        ui.add_space(crate::workspace::frame::TABLE_GRIP_W);
        ecad_widgets::prim::body(ui, tr!("reports.panel.group"), true);
        r.list.parts.group_picker(ui, &r.names);
        r.bom_tools(ui, &mut out, false);
        click = head.and_then(|h| h.show(ui));
        if let Some(n) = r.note.clone() {
            ecad_widgets::live::announce_new(ui.ctx(), "ecad.parts_list", &n);
            ecad_widgets::prim::note(ui, &n, Tone::Neutral);
        }
    });
    ui.horizontal(|ui| {
        ui.add_space(space::S);
        ecad_widgets::prim::note(ui, tr!("reports.list.how_bought_works"), Tone::Neutral);
    });
    // Export ▸ CSV file: the ribbon asks; the path is typed here.
    if let Some(path) = r.export.as_mut() {
        let (mut go, mut cancel) = (false, false);
        ui.horizontal(|ui| {
            ui.add_space(space::S);
            ecad_widgets::prim::body(ui, tr!("reports.panel.save_as"), true);
            let e = crate::shell::pick::path_field(ui, path, "ecad.reports.export.path", crate::shell::pick::list_out(path), Some(520.0));
            go = ui.add(ecad_widgets::prim::Button::new(tr!("reports.panel.save")).kind(ecad_widgets::prim::Kind::Primary).small()).clicked()
                || (e.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)));
            cancel = ui.add(ecad_widgets::prim::Button::new(tr!("agent.undo_session.cancel")).small()).clicked();
        });
        if go {
            out = Some(crate::reports::panel::Out::Export(path.clone()));
        }
        if cancel || go {
            r.export = None;
        }
    }
    // + Item: the new item's description is typed here; Enter or Add adds it (`bomitem`), one step. Left blank, the
    // item is added without one (Checks names it).
    if let Some(text) = r.item.as_mut() {
        let words = tr!("reports.list.new_item");
        let given = name_line(
            ui,
            words,
            tr!("plc.slot_editor.add"),
            crate::reports::panel::ITEM_ENTRY,
            tr!("prompt.reports.interact.item_description"),
            text,
        );
        if given == Some(true) {
            let description = text.trim();
            let params = if description.is_empty() { serde_json::json!({}) } else { serde_json::json!({"description": description}) };
            out = Some(crate::reports::panel::Out::Run(format!("bomitem {params}")));
        }
        if given.is_some() {
            r.item = None;
        }
    }
    // New group, or a group's new name: typed here; Enter or the button gives it, one step.
    if let Some((of, text)) = r.group_name.as_mut() {
        let words = if of.is_some() { tr!("reports.list.rename_group") } else { tr!("ribbon.button.new_group") };
        let does = if of.is_some() { tr!("commands.actions.rename") } else { tr!("plc.slot_editor.add") };
        match name_line(ui, words, does, crate::reports::panel::GROUP_ENTRY, words, text) {
            Some(true) if !text.trim().is_empty() => {
                use ecad_electrical::reports::commands::item_order::BomgroupParams;
                let p = BomgroupParams { group: of.map(|g| g.hex()), name: Some(text.trim().to_string()), ..BomgroupParams::default() };
                out = group_line(&p).map(crate::reports::panel::Out::Run);
                r.group_name = None;
                r.list.parts.set_group(Some(PartColumn::ItemGroup));
            }
            Some(false) => r.group_name = None,
            _ => {}
        }
    }
    ui.add_space(space::XS);
    let p = &mut r.list.parts;
    let mut open = None;
    // An Order qty picked or typed (blank: as worked out), or a field of the part.
    let mut typed: Option<(usize, ColumnId, String)> = None;
    // The table takes the room that is left, as the workspaces' other tables do.
    let room = ui.available_size();
    let events = ui
        .allocate_ui(room, |ui| {
            ui.set_min_height(room.y);
            p.table.show(ui, &p.source)
        })
        .inner;
    // What a menu or a drop does to the order, for every row picked when it is on one of them.
    let picked_with = |p: &PartsTable, k: usize| -> Vec<usize> {
        if p.table.selection.contains(k) { p.table.selection.keys().iter().copied().collect() } else { vec![k] }
    };
    if let Some((k, item)) = p.table.take_menu() {
        let web = crate::shell::web::menu(p.source.web.get(k)).len();
        if item < web {
            crate::shell::web::open_item(ui.ctx(), p.source.web.get(k), item);
        } else if let Some((group, _)) = p.source.moves(k).into_iter().nth(item - web) {
            let rows = p.source.rows_of(&picked_with(p, k), |_| true);
            out = rows.and_then(|r| place_line(r, None, Some(group.map(|g| g.hex())))).map(crate::reports::panel::Out::Run);
        }
    }
    if let Some((k, Some(onto))) = p.table.take_dropped() {
        let item = p.source.item(onto).parse().ok();
        let rows = p.source.rows_of(&picked_with(p, k), |_| true).filter(|_| item.is_some());
        out = rows.and_then(|r| place_line(r, item, None)).map(crate::reports::panel::Out::Run);
    }
    if let Some((k, group)) = p.table.take_dropped_into()
        && let Some(group) = p.source.head(&group).map(|h| h.group)
    {
        let rows = p.source.rows_of(&picked_with(p, k), |_| true);
        out = rows.and_then(|r| place_line(r, None, Some(group.map(|g| g.hex())))).map(crate::reports::panel::Out::Run);
    }
    if let Some((group, item)) = p.table.take_heading_menu()
        && let Some(id) = p.source.head(&group).and_then(|h| h.group)
    {
        use ecad_electrical::reports::commands::item_order::BomgroupParams;
        let at = p.own.groups.iter().position(|(g, _)| *g == id).unwrap_or_default();
        let of = BomgroupParams { group: Some(id.hex()), ..BomgroupParams::default() };
        let to = |n: usize| u32::try_from(n).ok();
        let change = match item {
            0 => {
                let name = p.own.groups.get(at).map(|(_, n)| n.clone()).unwrap_or_default();
                r.group_name = Some((Some(id), name));
                None
            }
            1 => Some(BomgroupParams { to: to(at), ..of }),
            2 => Some(BomgroupParams { to: to(at + 2), ..of }),
            _ => Some(BomgroupParams { delete: Some(true), ..of }),
        };
        out = change.and_then(|c| group_line(&c)).map(crate::reports::panel::Out::Run).or(out);
    }
    for e in events {
        if p.source.asks_checks(&e) {
            continue;
        }
        match e {
            ecad_widgets::table::TableEvent::Export(what) => crate::workspace::export(ui, what),
            ecad_widgets::table::TableEvent::Open(k) => open = Some(k),
            ecad_widgets::table::TableEvent::Commit { key, col, value } => typed = Some((key, col, value)),
            _ => {}
        }
    }
    if let Some((k, col, text)) = &typed {
        // Several rows picked, one of them changed: all of them are.
        let picked = picked_with(p, *k);
        out = p.source.line(*k, *col, text, &picked).map(crate::reports::panel::Out::Run);
    }
    p.picked = p.table.selection.cursor().or_else(|| p.table.selection.keys().iter().next().copied()).and_then(|k| r.items.get(k).copied().flatten());
    // A row opened (double-click or Enter): its first device on its page; an item is on no page, which is said.
    if let Some(k) = open {
        if r.items.get(k).copied().flatten().is_some() {
            r.note = Some(crate::text::label(crate::reports::panel::ITEM_NO_PAGE).to_string());
        } else if let Some(i) = r.shown.iter().position(|x| *x == k) {
            t.goto_report_row(Tab::Bom, i);
            return;
        }
    }
    if let Some(click) = click {
        t.page_head_clicked(click);
        return;
    }
    match out {
        Some(crate::reports::panel::Out::Export(path)) => t.export_report(&path),
        Some(crate::reports::panel::Out::Run(line)) => {
            let refusal = t.run_line(&line);
            if let Some(r) = t.dialogs.reports.as_mut() {
                if let (Some((k, col, _)), Some(why)) = (typed, &refusal) {
                    r.list.parts.table.refuse(k, col, why.clone());
                }
                r.ran(refusal);
            }
        }
        _ => {}
    }
}

impl crate::shell::app::App {
    /// Whether a Parts list ribbon button can run now, and why not.
    pub(crate) fn parts_run_enabled(&mut self, run: crate::commands::ribbon::PartsRun) -> Result<(), Greyed> {
        use crate::commands::ribbon::PartsRun;
        if !self.project_open() || self.dialogs.reports.is_none() {
            return Err(Greyed::from(tr!("shell.ribbon.open_a_project").to_string()));
        }
        match run {
            PartsRun::Item | PartsRun::NewGroup if !self.writable() => {
                Err(Greyed::from(crate::text::label(crate::commands::actions::READ_ONLY).to_string()))
            }
            _ => Ok(()),
        }
    }

    /// Whether the list is grouped as `run` groups it (its ribbon button shows as on).
    pub(crate) fn parts_run_lit(&self, run: crate::commands::ribbon::PartsRun) -> bool {
        use crate::commands::ribbon::PartsRun;
        self.dialogs.reports.as_ref().is_some_and(|r| match run {
            PartsRun::Group => r.list.parts.grouped().is_none(),
            PartsRun::Supplier => r.list.parts.by_supplier(),
            PartsRun::MyGroups => r.list.parts.grouped() == Some(PartColumn::ItemGroup),
            PartsRun::Item | PartsRun::NewGroup | PartsRun::CsvFile => false,
        })
    }

    /// Run a Parts list ribbon button.
    pub(crate) fn parts_run(&mut self, run: crate::commands::ribbon::PartsRun) {
        use crate::commands::ribbon::PartsRun;
        match run {
            PartsRun::Group => {
                if let Some(r) = self.dialogs.reports.as_mut() {
                    let by = r.list.parts.grouped().is_none().then_some(PartColumn::Location);
                    r.list.parts.set_group(by);
                }
            }
            PartsRun::Supplier => {
                if let Some(r) = self.dialogs.reports.as_mut() {
                    let by = (!r.list.parts.by_supplier()).then_some(PartColumn::Supplier);
                    r.list.parts.set_group(by);
                }
            }
            PartsRun::MyGroups => {
                if let Some(r) = self.dialogs.reports.as_mut() {
                    let on = r.list.parts.grouped() == Some(PartColumn::ItemGroup);
                    r.list.parts.set_group((!on).then_some(PartColumn::ItemGroup));
                }
            }
            // A line over the list takes the group's name.
            PartsRun::NewGroup => {
                if let Some(r) = self.dialogs.reports.as_mut() {
                    r.group_name = Some((None, String::new()));
                }
            }
            PartsRun::CsvFile => {
                if let Some(r) = self.dialogs.reports.as_mut() {
                    let list = if r.list.parts.purchase { "purchase" } else { r.tab.file() };
                    r.export = Some(format!("{}-{list}.csv", r.stem));
                }
            }
            // A line over the list takes the new item's description (Enter or Add adds it).
            PartsRun::Item => {
                if let Some(r) = self.dialogs.reports.as_mut() {
                    r.item = Some(String::new());
                }
            }
        }
    }
}
