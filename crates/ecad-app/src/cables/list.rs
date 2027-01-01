//! Project ▸ Cables: every cable with type, cores, length, ends, cores used
//! and checks, as the one table over the cable report (`ReportModels::cable_table`); under it the
//! selected cable's core table (`ReportModels::core_table`). The cable drawn end
//! to end ([`crate::cables::view`]) with each core in its cable type's colour; the glands' sizes come
//! with the cable manager and show a dash. A cable not drawn
//! yet shows its planned ends and a `not drawn` badge; the ribbon's **Add cable** builds one; Properties
//! edits it ([`crate::cables::editor`]).
//!
//! **Update map:** see [`crate::reports::report`]: the cable copy is taken again only when the report
//! models were worked out again, and only while the tab is shown; the core table also when another
//! cable is selected.

use crate::checks::column::Checked as _;
use crate::reports::report::{user_cell, user_columns, user_field};
use ecad_electrical::cables::CableField;
use ecad_electrical::cables::commands::core_edit::Grouping;
use ecad_electrical::cables::cores::CoreState;
use ecad_electrical::checks::About;
use ecad_electrical::reports::kept::{CableColumn, CoreColumn, ReportModels};
use ecad_model::CableId;
use ecad_model::objects::fields::Object;
use ecad_model::objects::report::{FilterLine, FilterValue, SortLine, Test};
use ecad_model::objects::wire::WireSize;
use ecad_text_macros::{en, tr};
use ecad_widgets::prim::Tone;
use ecad_widgets::table::{Cell, Changed, Column, ColumnId, Holds, Table, TableEvent, TableSource, Width};

use crate::reports::report::{From, ReportColumns, ReportRows};
use crate::reports::to_page::{Aspect, ListPage, OnScreen, Pages};

pub const CABLE: ColumnId = ColumnId(0);
pub const TYPE: ColumnId = ColumnId(1);
pub const CORES: ColumnId = ColumnId(2);
pub const LENGTH: ColumnId = ColumnId(3);
pub const FROM: ColumnId = ColumnId(4);
pub const TO: ColumnId = ColumnId(5);
pub(crate) const GLANDS: ColumnId = ColumnId(6);
pub(crate) const USED: ColumnId = ColumnId(7);
/// The web addresses of the cable's part.
pub const DATASHEET: ColumnId = ColumnId(9);
pub const LINK: ColumnId = ColumnId(10);

/// Shown when they are ticked: what the report says besides.
const MORE: [(ColumnId, CableColumn, f32); 8] = [
    (ColumnId(11), CableColumn::FromLocation, 130.0),
    (ColumnId(12), CableColumn::ToLocation, 130.0),
    (ColumnId(13), CableColumn::PlannedFrom, 130.0),
    (ColumnId(14), CableColumn::PlannedTo, 130.0),
    (ColumnId(15), CableColumn::Spare, 80.0),
    (ColumnId(16), CableColumn::Shield, 110.0),
    (ColumnId(17), CableColumn::Manufacturer, 130.0),
    (ColumnId(18), CableColumn::Drawn, 80.0),
];

/// The table's columns: the tag, type and length are typed in their cells (each one `cableedit`, as
/// Properties sets them); the rest is read from the drawing and the plan.
pub fn columns(names: &crate::reports::report::Names, lists: &crate::reports::report::Lists) -> Vec<Column> {
    let mut cols = vec![
        Column::set(CABLE.0, en!("cables.list.cable"), Width::Initial(90.0)).holds(Holds::Item),
        Column::set(TYPE.0, en!("cables.editor.cable_type"), Width::Initial(150.0)),
        Column::read(CORES.0, en!("cables.editor.cores"), Width::Initial(110.0)),
        Column::set(LENGTH.0, en!("cables.editor.length"), Width::Initial(80.0)),
        Column::read(FROM.0, en!("cables.list.from"), Width::Initial(390.0)),
        Column::read(TO.0, en!("cables.list.to"), Width::Initial(390.0)),
        Column::read(GLANDS.0, en!("cables.list.glands"), Width::Initial(120.0)),
        Column::read(USED.0, en!("cables.list.cores_used"), Width::Initial(110.0)),
        Column::read(DATASHEET.0, en!("wires.rating.datasheet"), Width::Initial(220.0)).off_until_ticked(),
        Column::read(LINK.0, en!("shell.web.link"), Width::Initial(220.0)).off_until_ticked(),
    ];
    cols.extend(MORE.iter().map(|(id, c, width)| Column::read(id.0, c.header(), Width::Initial(*width)).off_until_ticked()));
    cols.extend(user_columns(Object::Cable, names, Some(lists)));
    cols.push(crate::checks::column::column());
    cols
}

/// The column of a report that column `id` of the table shows; `None` for one that the screen alone has.
fn report_column(id: ColumnId) -> Option<CableColumn> {
    Some(match id {
        CABLE => CableColumn::Tag,
        TYPE => CableColumn::Type,
        CORES => CableColumn::Cores,
        LENGTH => CableColumn::Length,
        FROM => CableColumn::From,
        TO => CableColumn::To,
        GLANDS => CableColumn::Glands,
        USED => CableColumn::Used,
        _ => {
            if let Some((_, c, _)) = MORE.iter().find(|(more, ..)| *more == id) {
                return Some(*c);
            }
            let n = user_field(id)?;
            return Some(CableColumn::User(n));
        }
    })
}

/// The cable report as a table source.
#[derive(Debug)]
pub struct CablesSource {
    cols: Vec<Column>,
    pub rows: ReportRows,
    /// Each row's cable, and the rating results.
    pub ids: Vec<CableId>,
    pub rating: crate::wires::list::RatingCopy,
    /// Each row's drawn state and planned ends, from the cable rows.
    pub info: Vec<RowInfo>,
    /// Each row's cable type, by name (empty: none): the Type column shows and picks it.
    pub type_names: Vec<String>,
    /// What a user field with a list offers.
    lists: crate::reports::report::Lists,
    /// Each row's user fields.
    pub user: Vec<ecad_model::UserValues>,
    /// The words the search looks in: each row's, every column a report can have, read while there is a search.
    pub words: Vec<String>,
    /// What the rows are narrowed to (any of its words holds it), and the rows that match.
    pub find: String,
    /// **Include not-drawn cables** is off (view only).
    pub hide_not_drawn: bool,
    matches: Vec<usize>,
    checks: crate::checks::column::RowChecks,
}

impl crate::checks::column::Checked for CablesSource {
    crate::checks::column::kept!();
    fn about(&self, key: usize) -> Vec<About> {
        self.ids.get(key).map(|k| About::Cable(*k)).into_iter().collect()
    }
}

/// The cables a page of the table holds at first, and the choices in the panel's menu.
pub const CABLES_PER_PAGE: usize = 10;
pub const PER_PAGE_CHOICES: [usize; 4] = [5, 10, 15, 20];

impl CablesSource {
    /// Work out the rows that match the filter.
    pub fn refresh(&mut self) {
        let find = self.find.trim().to_lowercase();
        let hit = |k: &usize| find.is_empty() || self.words.get(*k).is_some_and(|w| w.contains(&find));
        self.matches = self.included().filter(hit).collect();
        self.checks.copied();
    }

    /// The rows of the cables listed: all, or the drawn ones alone.
    fn included(&self) -> impl Iterator<Item = usize> + '_ {
        self.rows.keys.iter().copied().filter(|k| !self.hide_not_drawn || self.drawn(*k))
    }

    /// Read the words the search looks in, while there is a search and they are not read yet.
    fn read_words(&mut self, doc: &ecad_model::Document, o: &ReportModels) {
        if !self.find.trim().is_empty() && self.words.len() != self.ids.len() {
            self.words = o.cables().into_iter().map(|r| o.cable_words(doc, r)).collect();
        }
    }
}

/// What a row shows beyond the report's columns.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct RowInfo {
    pub drawn: bool,
    /// Each end's plan (`=PUMP +CAB1`), from, to.
    pub planned: [Option<String>; 2],
    pub glands: [Option<String>; 2],
    /// The web addresses of its part, its own or its type's.
    pub web: crate::shell::web::Addresses,
    /// The offered cores no member uses; `None` when no offer is known.
    pub spare: Option<usize>,
}

/// The empty list's words.
pub const EMPTY: &str = "No cables yet. The ribbon's Add cable builds one; a slash across wires draws one.";

impl Default for CablesSource {
    fn default() -> Self {
        Self {
            cols: columns(&Default::default(), &Default::default()),
            lists: Default::default(),
            rows: ReportRows::default(),
            ids: Vec::new(),
            rating: Default::default(),
            info: Vec::new(),
            words: Vec::new(),
            find: String::new(),
            hide_not_drawn: false,
            matches: Vec::new(),
            checks: Default::default(),
            type_names: Vec::new(),
            user: Vec::new(),
        }
    }
}

impl CablesSource {
    /// Row `k`'s rating result.
    pub fn rating(&self, k: usize) -> Option<&ecad_electrical::circuits::circuit::Rating> {
        self.ids.get(k).and_then(|c| self.rating.results.get(&ecad_electrical::circuits::RatedSubject::Cable(*c)))
    }

    /// Row `k`'s spare core count, when its offer is known.
    pub fn spare(&self, k: usize) -> Option<usize> {
        self.info.get(k).and_then(|i| i.spare)
    }

    /// Whether row `k`'s cable is drawn (unknown rows count as drawn).
    pub fn drawn(&self, k: usize) -> bool {
        self.info.get(k).is_none_or(|i| i.drawn)
    }
}

impl ReportColumns for CablesSource {
    fn rows(&self) -> &ReportRows {
        &self.rows
    }
    fn from(&self, col: ColumnId) -> From {
        match col {
            // Typed in place.
            CABLE | TYPE | LENGTH => From::Derived,
            CORES => From::Header(CableColumn::Cores.header()),
            _ if let Some((_, c, _)) = MORE.iter().find(|(id, ..)| *id == col) => From::Header(c.header()),
            // A cable not drawn shows its planned ends.
            FROM | TO => From::Derived,
            // Each end's gland, `M20, M20`.
            GLANDS => From::Derived,
            _ => From::Derived,
        }
    }
    fn derived(&self, k: usize, col: ColumnId) -> Cell {
        let r = &self.rows;
        match col {
            FROM | TO if self.drawn(k) => r.cell(k, if col == FROM { CableColumn::From } else { CableColumn::To }.header()),
            FROM | TO => {
                let side = usize::from(col == TO);
                match self.info.get(k).and_then(|i| i.planned.get(side).cloned().flatten()) {
                    Some(p) => Cell::read(format!("{p} (planned)")),
                    None => Cell::read(crate::reports::report::DASH),
                }
            }
            GLANDS => match self.info.get(k).map(|i| &i.glands) {
                Some([None, None]) | None => Cell::read(crate::reports::report::DASH),
                Some([a, b]) => {
                    let d = crate::reports::report::DASH;
                    Cell::Text(format!("{}, {}", a.as_deref().unwrap_or(d), b.as_deref().unwrap_or(d)))
                }
            },
            // The cable type, by name: the one thing the cable's cores, size and colours come from (typed, it picks
            // one of the project's cable types; no free text stands for a type).
            _ if let Some(cell) =
                user_cell(col, true, |n| self.user.get(k).map(|u| ecad_electrical::user_fields::text(u, n)).unwrap_or_default()) =>
            {
                cell
            }
            TYPE => Cell::Input(self.type_names.get(k).cloned().unwrap_or_default()),
            // The tag and length as typed (a value the report marks `?` is none yet).
            CABLE | LENGTH => {
                let header = if col == CABLE { CableColumn::Tag } else { CableColumn::Length }.header();
                Cell::Input(r.get(k, header).filter(|c| c.text != "?").map(|c| c.text.clone()).unwrap_or_default())
            }
            DATASHEET | LINK => {
                let web = self.info.get(k).and_then(|i| i.web[usize::from(col == LINK)].as_ref());
                Cell::read(web.map(ToString::to_string).unwrap_or_default())
            }
            USED => Cell::Text(tr!(
                "cables.list.k_of_k2",
                k = (r.text(k, CableColumn::Used.header())).to_string(),
                k2 = (r.text(k, CableColumn::Cores.header())).to_string()
            )),
            crate::checks::column::CHECKS => self.checks_cell(k),
            _ => Cell::Empty,
        }
    }
}

impl TableSource for CablesSource {
    type Key = usize;
    fn columns(&self) -> &[Column] {
        &self.cols
    }
    fn keys(&self) -> &[usize] {
        &self.matches
    }
    fn contains(&self, key: usize) -> bool {
        key < self.rows.rows.len()
    }
    fn cell(&self, key: usize, col: ColumnId) -> Cell {
        crate::reports::report::cell(self, key, col)
    }
    fn picks(&self, _: usize, col: ColumnId) -> ecad_widgets::pick::PickList {
        crate::reports::report::user_picks(&self.lists, Object::Cable, col)
    }
    fn chips(&self) -> &[&'static str] {
        crate::reports::report::MARKED
    }
    fn chip(&self, k: usize, _: usize) -> bool {
        self.rows.is_marked(k)
    }
    fn has_row_menu(&self) -> bool {
        true
    }
    fn row_menu(&self, key: usize) -> Vec<ecad_widgets::table::MenuItem> {
        crate::shell::web::menu(self.info.get(key).map(|i| &i.web))
    }
}

pub const CORE: ColumnId = ColumnId(0);
pub const COLOUR: ColumnId = ColumnId(1);
pub(crate) const FROM_END: ColumnId = ColumnId(2);
pub const WIRE: ColumnId = ColumnId(3);
pub const TO_END: ColumnId = ColumnId(4);
pub const STATUS: ColumnId = ColumnId(5);
/// The core size, the wire beyond the To end, and the Spare tick.
pub const SIZE: ColumnId = ColumnId(6);
pub(crate) const TO_END_WIRE: ColumnId = ColumnId(7);
pub(crate) const UNUSED: ColumnId = ColumnId(8);
/// The group a core belongs to: its pair or triple in a grouped offer (`4x2x0.25`).
pub const GROUP: ColumnId = ColumnId(9);
/// The Drain tick: the bare conductor touching the cable's screen.
pub const DRAIN: ColumnId = ColumnId(10);
/// The Spare tick: a plain toggle in the core table (the column's header names it), the
/// shared `Cell::Toggle`; its accessible name.
pub const NOT_USED_TOGGLE: &str = "Toggle";

/// What a core has of its own.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct OfCore {
    /// Its size, wherever it comes from, with its unit.
    pub size: String,
    /// Whether that size is its own, not its cable's.
    pub own_size: bool,
    /// The pair or group it is in.
    pub group: Option<u16>,
    /// Its colour, over its label's and its cable type's.
    pub colour: Option<String>,
}

/// One cable's cores (`ReportModels::core_table`).
#[derive(Debug)]
pub struct CoresSource {
    cols: Vec<Column>,
    pub rows: ReportRows,
    /// The selected cable's cable type colours, in core order; its core size; per
    /// row, the wire beyond the To end; the cores marked Spare.
    pub colours: Vec<String>,
    pub size: String,
    /// Per core label: the core's size (its own, else its offer's, else its cable type's) and its group.
    pub per_core: std::collections::BTreeMap<String, OfCore>,
    /// Per row, the wire beyond the core at its From end and at its To end (a wire that is not the cable's).
    pub beyond: [Vec<String>; 2],
    pub unused: std::collections::BTreeSet<String>,
    /// The cores ticked as the cable's drain.
    pub drains: std::collections::BTreeSet<String>,
    /// Each row's state against the cable's offer.
    pub states: Vec<ecad_electrical::cables::cores::CoreState>,
    /// Whether the selected cable is drawn.
    pub drawn: bool,
    /// The page of cores shown, how many a page holds (as many as the panel has room for), and its rows.
    pub page: usize,
    pub per_page: usize,
    shown: Vec<usize>,
    /// Each row's wire, where its core has one.
    wires: Vec<Option<ecad_model::WireId>>,
    checks: crate::checks::column::RowChecks,
    /// The rows picked, and whether the project can be written: what a row's menu goes by.
    picked: std::collections::BTreeSet<usize>,
    writable: bool,
}

impl crate::checks::column::Checked for CoresSource {
    crate::checks::column::kept!();
    fn about(&self, key: usize) -> Vec<About> {
        self.wires.get(key).copied().flatten().map(About::Wire).into_iter().collect()
    }
}

/// What a row of Cores offers on a right-click, for the cores picked.
const TOGETHER: [Grouping; 3] = [Grouping::Pair, Grouping::Group, Grouping::None];

impl CoresSource {
    /// The size of row `k`'s core, with its unit: its own, else its cable's; empty when neither is known.
    fn size_of(&self, k: usize) -> String {
        let of_cable = || WireSize::parse(&self.size).map_or_else(|| self.size.clone(), |s| s.shown());
        self.core(k).map(|c| c.size.clone()).filter(|s| !s.is_empty()).unwrap_or_else(of_cable)
    }

    /// Whether the cores are not all of one size.
    fn sizes_differ(&self) -> bool {
        let mut all = self.rows.keys.iter().map(|k| self.size_of(*k));
        let first = all.next();
        all.any(|s| Some(s) != first)
    }

    /// The rows a right-click on row `k` is about: those picked when it is one of them, else that row.
    fn meant(&self, k: usize) -> std::collections::BTreeSet<usize> {
        if self.picked.contains(&k) { self.picked.clone() } else { [k].into() }
    }

    /// Why the cores of `rows` cannot be put together `how`, in words; `None` when they can.
    fn greyed(&self, rows: &std::collections::BTreeSet<usize>, how: Grouping) -> Option<String> {
        let greyed = match how {
            Grouping::Pair => (rows.len() != 2).then(|| tr!("cables.cores.pick_two")),
            Grouping::Group => (rows.len() < 2).then(|| tr!("cables.cores.pick_more")),
            Grouping::None => rows.iter().all(|k| self.core(*k).is_none_or(|c| c.group.is_none())).then(|| tr!("cables.cores.pick_grouped")),
        };
        greyed.map(|why| why.to_string())
    }
    /// Row `k`'s wire at the From end and at the To end: the wire beyond the core there, else the core's own number
    /// at an end with none (both ends with none: the own number at From).
    pub fn end_wires(&self, k: usize) -> (String, String) {
        let own = self.rows.text(k, CoreColumn::WireNumber.header());
        let at = |i: usize| self.beyond[i].get(k).cloned().unwrap_or_default();
        match (at(0), at(1)) {
            (f, t) if f.is_empty() && t.is_empty() => (own, t),
            (f, t) if f.is_empty() => (own, t),
            (f, t) if t.is_empty() => (f, own),
            both => both,
        }
    }

    /// Row `k`'s core colour (its own, else its label when that is a colour code, else the cable type's).
    pub fn colour(&self, k: usize) -> Option<String> {
        if let Some(own) = self.core(k).and_then(|c| c.colour.clone()) {
            return Some(own);
        }
        ecad_electrical::cables::words::core_colour(&self.rows.text(k, CoreColumn::Core.header()), k, &self.colours)
    }

    /// The rows of the page shown.
    pub fn shown(&self) -> &[usize] {
        &self.shown
    }

    /// Show page `page` of the cores (the last one when there are fewer).
    pub fn set_page(&mut self, page: usize) {
        let per = self.per_page.max(1);
        let pages = self.rows.keys.len().div_ceil(per).max(1);
        self.page = page.min(pages - 1);
        self.shown = self.rows.keys.iter().copied().skip(self.page * per).take(per).collect();
    }

    /// Row `k`'s core: what it has of its own.
    fn core(&self, k: usize) -> Option<&OfCore> {
        self.per_core.get(&self.rows.text(k, CoreColumn::Core.header()))
    }

    /// Row `k`'s state against the offer.
    pub fn state(&self, k: usize) -> Option<CoreState> {
        self.states.get(k).copied()
    }

    /// Whether row `k`'s core is marked Spare.
    pub fn is_unused(&self, k: usize) -> bool {
        self.unused.contains(&self.rows.text(k, CoreColumn::Core.header()))
    }

    /// Whether row `k`'s core is open: not connected at both ends, not ticked.
    pub fn is_open(&self, k: usize) -> bool {
        let r = &self.rows;
        !self.is_unused(k)
            && (self.state(k) == Some(CoreState::Spare)
                || r.text(k, CoreColumn::From.header()).is_empty()
                || r.text(k, CoreColumn::To.header()).is_empty())
    }
}

impl Default for CoresSource {
    fn default() -> Self {
        Self {
            cols: vec![
                Column::read(CORE.0, en!("cables.list.core"), Width::Initial(80.0)).holds(Holds::Item),
                Column::pick(COLOUR.0, en!("cables.list.colour"), Width::Initial(130.0)),
                Column::pick(SIZE.0, en!("checks.which.field_size"), Width::Initial(110.0)),
                Column::set(GROUP.0, en!("cables.list.pair_or_group"), Width::Initial(110.0)),
                Column::read(FROM_END.0, en!("cables.list.from"), Width::Initial(230.0)),
                Column::read(WIRE.0, en!("cables.list.wire"), Width::Initial(120.0)),
                Column::read(TO_END.0, en!("cables.list.to"), Width::Initial(230.0)),
                Column::read(TO_END_WIRE.0, en!("cables.list.wire"), Width::Initial(120.0)),
                Column::read(STATUS.0, en!("cables.list.status"), Width::Initial(150.0)),
                Column::read(DRAIN.0, en!("cables.list.drain"), Width::Initial(80.0)),
                Column::read(UNUSED.0, en!("cables.list.spare"), Width::Initial(80.0)),
                crate::checks::column::column(),
            ],
            rows: ReportRows::default(),
            colours: Vec::new(),
            size: String::new(),
            per_core: std::collections::BTreeMap::new(),
            beyond: [Vec::new(), Vec::new()],
            unused: Default::default(),
            drains: Default::default(),
            states: Vec::new(),
            drawn: true,
            page: 0,
            per_page: 10,
            shown: Vec::new(),
            wires: Vec::new(),
            checks: Default::default(),
            picked: Default::default(),
            writable: false,
        }
    }
}

impl ReportColumns for CoresSource {
    fn rows(&self) -> &ReportRows {
        &self.rows
    }
    fn from(&self, col: ColumnId) -> From {
        match col {
            CORE => From::Header(CoreColumn::Core.header()),
            // Each end's wire follows its end ([`CoresSource::end_wires`]).
            WIRE => From::Derived,
            _ => From::Derived,
        }
    }
    fn derived(&self, k: usize, col: ColumnId) -> Cell {
        match (col, self.state(k)) {
            // The colour's bar, then its code.
            (COLOUR, _) => self.colour(k).map_or_else(|| Cell::Input(String::new()), |c| Cell::Colour(crate::cables::view::bars(&c), c)),
            (GROUP, _) => self.core(k).and_then(|c| c.group).map_or_else(|| Cell::Input(String::new()), |g| Cell::Input(g.to_string())),
            (SIZE, _) => Cell::Input(self.size_of(k)),
            // A core marked spare goes nowhere; one only not wired yet has its ends still to come.
            (FROM_END | WIRE | TO_END | TO_END_WIRE, Some(CoreState::Spare)) if self.is_unused(k) => Cell::NotApplicable,
            // An unwired offered core has no From end (it is open, not "spare").
            (FROM_END, Some(CoreState::Spare)) => Cell::Empty,
            (FROM_END, _) => Cell::Text(self.rows.text(k, CoreColumn::From.header())),
            (TO_END, _) => self.rows.cell(k, CoreColumn::To.header()),
            (WIRE, _) => {
                let w = self.end_wires(k).0;
                if w.is_empty() { Cell::Empty } else { Cell::Text(w) }
            }
            (TO_END_WIRE, _) => {
                let w = self.end_wires(k).1;
                if w.is_empty() { Cell::Empty } else { Cell::Text(w) }
            }
            (STATUS, _) if self.is_unused(k) => Cell::read(tr!("cables.list.spare_lower")),
            // An unwired core is "not assigned": read on a cable not
            // drawn, an error on a drawn one.
            (STATUS, Some(CoreState::Spare)) if !self.drawn => Cell::read(tr!("cables.list.not_assigned")),
            (STATUS, Some(CoreState::Spare)) => Cell::Badge(tr!("cables.list.not_assigned").into(), Tone::Error),
            (STATUS, _) if self.is_open(k) => Cell::Badge(tr!("cables.list.open_end").into(), Tone::Error),
            (STATUS, Some(CoreState::Used)) => Cell::Badge(crate::text::label("connected").into(), Tone::Ok),
            (STATUS, Some(CoreState::Drain)) => Cell::Badge(crate::text::label(CoreState::Drain.word()).to_string(), Tone::Ok),
            (STATUS, Some(state)) => Cell::Badge(crate::text::label(state.word()).to_string(), Tone::Warning),
            (STATUS, None) => Cell::Empty,
            (UNUSED, _) => Cell::Toggle(self.is_unused(k)),
            (crate::checks::column::CHECKS, _) => self.checks_cell(k),
            (DRAIN, _) => Cell::Toggle(self.drains.contains(&self.rows.text(k, CoreColumn::Core.header()))),
            _ => Cell::Empty,
        }
    }
}

impl TableSource for CoresSource {
    type Key = usize;
    fn columns(&self) -> &[Column] {
        &self.cols
    }
    fn keys(&self) -> &[usize] {
        &self.shown
    }
    fn contains(&self, key: usize) -> bool {
        key < self.rows.rows.len()
    }
    /// The colours or the sizes a core can be given, its cable type's first.
    fn picks(&self, k: usize, col: ColumnId) -> ecad_widgets::pick::PickList {
        let given = ecad_widgets::pick::PickItem { text: tr!("wires.colour.as_the_type").into(), ..Default::default() };
        if col == SIZE {
            let own = self.core(k).filter(|c| c.own_size).map(|c| c.size.clone()).unwrap_or_default();
            let sizes = self.per_core.values().map(|c| c.size.as_str()).chain([self.size.as_str()]).filter_map(WireSize::parse);
            return crate::settings::potential_wire::sizes_of(given, sizes, own);
        }
        crate::wires::colour::list(Some(given), None, self.core(k).and_then(|c| c.colour.clone()).unwrap_or_default())
    }
    fn has_row_menu(&self) -> bool {
        self.writable
    }
    fn row_menu(&self, key: usize) -> Vec<ecad_widgets::table::MenuItem> {
        let rows = self.meant(key);
        let item = |how: Grouping| {
            let label = match how {
                Grouping::Pair => tr!("cables.cores.pair"),
                Grouping::Group => tr!("cables.cores.group"),
                Grouping::None => tr!("cables.cores.ungroup"),
            };
            ecad_widgets::table::MenuItem { label: label.into(), greyed: self.greyed(&rows, how), key: None }
        };
        TOGETHER.map(item).into()
    }
    fn cell(&self, key: usize, col: ColumnId) -> Cell {
        crate::reports::report::cell(self, key, col)
    }
}

/// The Cables tab's state.
#[derive(Debug)]
pub struct CablesView {
    pub source: CablesSource,
    pub table: Table<usize>,
    /// How many cables a page of the table holds.
    pub per_page: usize,
    /// Each row's cable and where it is drawn.
    pub ids: Vec<CableId>,
    pub gos: Vec<Option<(ecad_model::PageId, ecad_model::Pt)>>,
    pub cores: CoresSource,
    /// The pages that show a cable list, and what each shows.
    pub pages: Pages<CableColumn>,
    pub core_table: Table<usize>,
    /// The cable whose cores are shown, and the copy it was read at.
    cores_of: Option<(CableId, (u64, u64))>,
    /// The cable whose page of cores is shown.
    cores_shown_for: Option<CableId>,
    seen: Option<(u64, u64)>,
    pub copies: u64,
    /// Cable view (0) or Cores only (1), and the
    /// selected cable's colours as read at a change count.
    pub view: usize,
    /// The person last clicked in Cores (not in the cables): the ribbon's Remove takes the picked core.
    pub cores_focus: bool,
    /// The selected cable has a cable type: Remove on one of its cores marks it spare instead.
    pub selected_typed: bool,
    /// Why the picked core could not be removed, shown over the cores.
    pub core_refusal: Option<String>,
    /// The details pane below the list (closed: a plain list).
    pub details: bool,
    colours_of: Option<(CableId, u64, Option<(CableId, (u64, u64))>)>,
    /// The selected cable's editor, a cable to select once the list has it (after Add cable or Show
    /// cores), and the cables not drawn (each with its line).
    pub edit: crate::cables::editor::Editor,
    pub pending_select: Vec<CableId>,
    pub undrawn: Vec<(CableId, String)>,
    /// The Details pane's tab, Cable (0) or Checks (1), and the
    /// selected cable's Checks rows with their place (`2/E3`), read with its copy.
    /// The three panels: their order and which are folded.
    pub(crate) stack: crate::workspace::panels::Stack,
    pub detail_tab: usize,
}

impl Default for CablesView {
    fn default() -> Self {
        let mut table = Table::new("ecad.lists.cables", "cables");
        table.toolbar = false;
        table.empty = crate::text::label(EMPTY);
        let mut core_table = Table::new("ecad.lists.cables.cores", "cores");
        core_table.toolbar = false;
        core_table.empty = tr!("cables.list.select_a_cable_to_see_its");
        Self {
            source: CablesSource::default(),
            table,
            per_page: CABLES_PER_PAGE,
            ids: Vec::new(),
            gos: Vec::new(),
            cores: CoresSource::default(),
            core_table,
            cores_of: None,
            cores_shown_for: None,
            seen: None,
            copies: 0,
            view: 0,
            cores_focus: false,
            selected_typed: false,
            core_refusal: None,
            details: false,
            colours_of: None,
            edit: Default::default(),
            pending_select: Vec::new(),
            undrawn: Vec::new(),
            pages: Pages::default(),
            stack: crate::workspace::panels::Stack::new(3),
            detail_tab: 0,
        }
    }
}

impl CablesView {
    /// What is chosen on the list now, as a report has it. The cable schedule has columns the table has not, so its own
    /// columns are kept but for those hidden here, with the ones ticked here after them.
    pub fn chosen(&self) -> OnScreen<CableColumn> {
        let sort = self
            .table
            .view
            .sort()
            .and_then(|(col, dir)| Some(SortLine { field: report_column(col)?, descending: dir == ecad_widgets::table::Dir::Desc }));
        let shown = self.table.columns_shown(&self.source);
        let usual: Vec<CableColumn> = self.pages.usual.iter().flat_map(|[usual, _]| &usual.columns).map(|c| c.field).collect();
        // One that is off until it is ticked was not hidden by a person.
        let hidden: Vec<CableColumn> =
            self.source.cols.iter().filter(|c| !c.off && !shown.contains(&c.id)).filter_map(|c| report_column(c.id)).collect();
        let mut columns: Vec<CableColumn> = usual.iter().copied().filter(|c| !hidden.contains(c)).collect();
        let ticked = self.source.cols.iter().filter(|c| c.off && shown.contains(&c.id)).filter_map(|c| report_column(c.id));
        columns.extend(ticked.filter(|c| !usual.contains(c)));
        OnScreen {
            search: self.source.find.trim().to_string(),
            filter: self.source.hide_not_drawn.then(drawn_alone).flatten().into_iter().collect(),
            sort,
            group: None,
            columns: Some(columns).filter(|c| !c.is_empty() && *c != usual),
        }
    }

    /// What of the choices no page can show, since only the screen has it: a sort by such a column. In words.
    pub(crate) fn left_out(&self) -> Vec<String> {
        let by = self.table.view.sort().map(|(col, _)| col).filter(|col| report_column(*col).is_none());
        let column = by.and_then(|col| self.source.cols.iter().find(|c| c.id == col));
        let said = |c: &Column| tr!("reports.to_page.sorted_by_screen_only", column = crate::text::label(&c.title).to_string());
        column.map(said).into_iter().collect()
    }

    /// The page whose choices are nearest to the list's, and how they differ; `None` when a page shows the list as it is, or
    /// no page does.
    pub fn differs(&self) -> Option<(&ListPage<CableColumn>, Vec<Aspect>)> {
        let (page, how) = self.pages.nearest(&self.chosen(), |_| true)?;
        (!how.is_empty()).then_some((page, how))
    }

    /// Bring the copies up to date (the cables when the models were worked out again; the cores also
    /// when the selected cable changed).
    pub fn sync(&mut self, serial: u64, doc: &ecad_model::Document, o: &ReportModels) {
        let key = (serial, o.build_id);
        if self.seen != Some(key) {
            self.seen = Some(key);
            self.source.rows.take(o.cable_table());
            let rows = o.cables();
            let was = std::mem::replace(&mut self.ids, rows.iter().map(|r| r.cable).collect());
            // The rows are in tag order, so a new tag moves them: the same cables stay picked.
            if was != self.ids && !self.table.selection.is_empty() {
                let now: std::collections::BTreeMap<_, _> = self.ids.iter().enumerate().map(|(k, c)| (*c, k)).collect();
                self.table.selection.remap(|k| was.get(k).and_then(|c| now.get(c)).copied());
            }
            self.source.ids = self.ids.clone();
            self.gos = rows.iter().map(|r| r.go).collect();
            self.source.info = rows
                .iter()
                .map(|r| RowInfo {
                    drawn: r.drawn,
                    planned: r.planned.clone(),
                    glands: r.glands.clone(),
                    web: crate::shell::web::read([r.buys.datasheet.as_deref(), r.buys.link.as_deref()]),
                    spare: r.count.spare_count(),
                })
                .collect();
            // The cables not drawn, each with its line (`-W03  H07RN-F 4G1.5 · +CAB1 → +FIELD`).
            self.undrawn = rows.iter().filter(|r| !r.drawn).map(|r| (r.cable, undrawn_line(r))).collect();
            self.undrawn.sort_by(|a, b| a.1.cmp(&b.1));
            self.copies += 1;
            self.source.words.clear();
            self.source.read_words(doc, o);
            self.source.refresh();
            let want: std::collections::BTreeSet<CableId> = self.pending_select.iter().copied().collect();
            let found: Vec<usize> = self.ids.iter().enumerate().filter(|(_, c)| want.contains(c)).map(|(k, _)| k).collect();
            if !found.is_empty() {
                // A new cable is not hidden by a search, nor for not being drawn.
                self.source.find.clear();
                self.source.hide_not_drawn &= found.iter().all(|k| self.source.drawn(*k));
                self.source.refresh();
            }
            self.table.update(&self.source, Changed::All);
            if !found.is_empty() {
                self.pending_select.clear();
                self.table.go_to(&self.source, &found);
            }
            // The first cable is shown until one is picked.
            if self.table.selection.is_empty()
                && let Some(first) = self.table.view.visible_keys().first().copied()
            {
                self.table.selection.set([first]);
            }
        }
        let selected = self.selected().and_then(|k| self.ids.get(k).copied());
        let want = selected.map(|c| (c, key));
        if want != self.cores_of {
            self.cores_of = want;
            match selected {
                Some(c) => {
                    let (table, states) = o.core_rows(c);
                    self.cores.rows.take(table);
                    self.cores.states = states;
                    self.cores.wires = o.core_wires(c);
                }
                None => {
                    self.cores.rows = ReportRows::default();
                    self.cores.states = Vec::new();
                    self.cores.wires = Vec::new();
                }
            }
            // Another cable, or its cores read again: the page it was on, from its first row when it is new.
            self.cores.set_page(if selected == self.cores_shown_for { self.cores.page } else { 0 });
            if selected != self.cores_shown_for {
                self.core_table.selection.set([]);
            }
            self.cores_shown_for = selected;
            self.cores.checks.copied();
            self.core_table.update(&self.cores, Changed::All);
        }
    }

    /// Bring the rating copy up to date and patch the Checks cells of the re-checked
    /// cables only.
    pub(crate) fn sync_rating(&mut self, serial: u64, kept: &ecad_electrical::circuits::kept::Kept) {
        match self.source.rating.sync(serial, kept) {
            None => self.table.update(&self.source, Changed::All),
            Some(v) if v.is_empty() => {}
            Some(v) => {
                let rows: Vec<usize> = self
                    .ids
                    .iter()
                    .enumerate()
                    .filter(|(_, c)| v.contains(&ecad_electrical::circuits::RatedSubject::Cable(**c)))
                    .map(|(k, _)| k)
                    .collect();
                if !rows.is_empty() {
                    self.table.update(&self.source, Changed::Keys(rows));
                }
            }
        }
    }

    /// The selected cable's core colours, size, ticks and far-side wires, and each
    /// cable's open cores; read again only when the selection or the project changed (as the
    /// cable copy itself is).
    pub(crate) fn sync_colours(&mut self, doc: &ecad_model::Document, count: u64) {
        use ecad_electrical::styles::cable;
        let selected = self.selected().and_then(|k| self.ids.get(k).copied());
        let want = selected.map(|c| (c, count, self.cores_of));
        if want == self.colours_of {
            return;
        }
        // Each row's cable type by name, read when the project changed (as the cable copy is).
        let names: Vec<String> = self
            .ids
            .iter()
            .map(|k| {
                doc.cables()
                    .get(k)
                    .and_then(|c| c.cable_type.as_ref())
                    .map(|t| ecad_model::registry::styles::name(doc, &cable::CATALOGUE, t))
                    .unwrap_or_default()
            })
            .collect();
        if names != self.source.type_names {
            self.source.type_names = names;
            self.table.update(&self.source, Changed::All);
        }
        let user: Vec<ecad_model::UserValues> = self.ids.iter().map(|k| doc.cables().get(k).map(|c| c.user.clone()).unwrap_or_default()).collect();
        let lists = crate::reports::report::lists(doc);
        let cols = columns(&ecad_electrical::required_fields::renamed(doc), &lists);
        if user != self.source.user || cols != self.source.cols || lists != self.source.lists {
            (self.source.user, self.source.cols, self.source.lists) = (user, cols, lists);
            self.source.refresh();
            self.table.update(&self.source, Changed::All);
        }
        self.colours_of = want;
        let c = &mut self.cores;
        c.colours = selected.map(|k| cable::core_colours(doc, k)).unwrap_or_default();
        // The editor's copy of the selected cable.
        match selected {
            Some(k) => self.edit.set_copy(crate::cables::editor::copy(doc, k)),
            None => self.edit.set_copy(crate::cables::editor::Copy::default()),
        }
        let c = &mut self.cores;
        c.drawn = selected.is_none_or(|k| ecad_electrical::cables::is_drawn(doc, k));
        c.size = selected.and_then(|k| cable::size(doc, k)).unwrap_or_default();
        c.per_core = selected
            .and_then(|k| doc.cables().get(&k))
            .map(|x| {
                let size = |m: &ecad_model::Core| cable::core_size(doc, x, m).map(|s| s.shown()).unwrap_or_default();
                let of = |m: &ecad_model::Core| OfCore {
                    size: size(m),
                    own_size: cable::has_own_size(doc, m),
                    group: m.group,
                    colour: m.colours.as_ref().map(ToString::to_string),
                };
                x.cores.iter().filter_map(|m| Some((m.label_str()?.to_string(), of(m)))).collect()
            })
            .unwrap_or_default();
        c.unused = selected
            .and_then(|k| doc.cables().get(&k))
            .map(|x| {
                // Spare is the stored core's purpose.
                x.cores.iter().filter(|m| m.is_spare()).filter_map(|m| m.label_str().map(str::to_string)).collect()
            })
            .unwrap_or_default();
        c.drains = selected
            .and_then(|k| doc.cables().get(&k))
            .map(|x| x.cores.iter().filter(|m| m.is_drain()).filter_map(|m| m.label_str().map(str::to_string)).collect())
            .unwrap_or_default();
        let rows = c.rows.rows.len();
        c.beyond = [CoreColumn::From, CoreColumn::To]
            .map(|end| (0..rows).map(|k| selected.map(|cab| beyond(doc, cab, &c.rows.text(k, end.header()))).unwrap_or_default()).collect());
        self.core_table.update(&self.cores, Changed::All);
        self.selected_typed = selected.and_then(|k| doc.cables().get(&k)).is_some_and(|x| x.cable_type.is_some());
    }

    /// The selected cable as drawn.
    pub fn drawing(&self, k: usize) -> crate::cables::view::Drawing {
        let rows = &self.source.rows;
        let words = [rows.text(k, CableColumn::Type.header()), rows.text(k, CableColumn::Length.header())]
            .into_iter()
            .filter(|w| !w.is_empty() && w != "?")
            .collect::<Vec<_>>()
            .join(" \u{b7} ");
        let c = &self.cores.rows;
        let differ = self.cores.sizes_differ();
        let cores = c
            .keys
            .iter()
            .map(|i| crate::cables::view::Core {
                label: c.text(*i, CoreColumn::Core.header()),
                colour: self.cores.colour(*i),
                size: Some(self.cores.size_of(*i)).filter(|s| differ && !s.is_empty()),
                wire: self.cores.end_wires(*i).0,
                from: if self.cores.state(*i) == Some(CoreState::Spare) { String::new() } else { c.text(*i, CoreColumn::From.header()) },
                to: c.text(*i, CoreColumn::To.header()),
                to_wire: self.cores.end_wires(*i).1,
                unused: self.cores.is_unused(*i),
            })
            .collect();
        // A cable not drawn shows its plan at each end.
        let info = self.source.info.get(k).cloned().unwrap_or(RowInfo { drawn: true, ..RowInfo::default() });
        let (from, to) = if info.drawn {
            (rows.text(k, CableColumn::From.header()), rows.text(k, CableColumn::To.header()))
        } else {
            (info.planned[0].clone().unwrap_or_default(), info.planned[1].clone().unwrap_or_default())
        };
        let glands = [info.glands[0].clone().unwrap_or_default(), info.glands[1].clone().unwrap_or_default()];
        crate::cables::view::Drawing { tag: rows.text(k, CableColumn::Tag.header()), words, from, to, cores, not_drawn: !info.drawn, glands }
    }

    /// Forget the copies.
    pub fn invalidate(&mut self) {
        self.seen = None;
        self.cores_of = None;
        self.colours_of = None;
        self.table.reset();
        self.core_table.reset();
    }

    /// The rows and the columns a file has: every cable listed, whatever page is shown, and no column that waits for its tick.
    fn for_file(&self) -> (Vec<usize>, Vec<Column>) {
        let shown = self.table.columns_shown(&self.source);
        let cols = self.source.cols.iter().filter(|c| !c.off || shown.contains(&c.id)).cloned().collect();
        (self.source.included().collect(), cols)
    }

    /// The cables listed as CSV.
    pub fn csv(&self) -> String {
        let (rows, cols) = self.for_file();
        ecad_widgets::table::export::csv(&self.source, &cols, &rows, self.table.view.words())
    }

    /// The cables listed, for a workbook.
    pub fn grid(&self) -> ecad_widgets::table::export::Grid {
        let (rows, cols) = self.for_file();
        ecad_widgets::table::export::grid(self.table.name, &self.source, &cols, &rows, self.table.view.words())
    }

    /// The selected cable's row.
    pub fn selected(&self) -> Option<usize> {
        self.table.selection.cursor().or_else(|| self.table.selection.keys().iter().next().copied())
    }

    /// The footer's counts: cables, cables without a length.
    pub fn counts(&self) -> (usize, usize) {
        let keys = &self.source.rows.keys;
        let lengths = self.source.rows.headers.contains(&CableColumn::Length.header());
        let no_length = keys.iter().filter(|k| !lengths || self.source.rows.text(**k, CableColumn::Length.header()).is_empty()).count();
        (keys.len(), no_length)
    }

    /// The core picked in Cores, by its label, while the person last clicked there.
    pub fn picked_core(&self) -> Option<String> {
        let k = self.core_table.selection.cursor().or_else(|| self.core_table.selection.keys().iter().next().copied())?;
        self.cores_focus.then(|| self.cores.rows.text(k, CoreColumn::Core.header()))
    }

    /// Every core picked in Cores, by its label, while the person last clicked there.
    pub fn picked_cores(&self) -> Vec<String> {
        self.picked_rows().into_iter().map(|k| self.cores.rows.text(k, CoreColumn::Core.header())).collect()
    }

    /// The rows of the cores picked, while the person last clicked in Cores.
    fn picked_rows(&self) -> std::collections::BTreeSet<usize> {
        let there = |k: &usize| self.cores_focus && self.cores.contains(*k);
        self.core_table.selection.keys().iter().copied().filter(there).collect()
    }

    /// Why the cores picked cannot be put together `how`, in words; `None` when they can.
    pub(crate) fn greyed_together(&self, how: Grouping) -> Option<String> {
        self.cores.greyed(&self.picked_rows(), how)
    }

    /// What was picked in the menu of a core's row; the cores it is about are picked with it.
    fn take_together(&mut self) -> Option<Grouping> {
        let (k, item) = self.core_table.take_menu()?;
        if !self.core_table.selection.contains(k) {
            self.core_table.selection.click(k);
        }
        self.cores_focus = true;
        TOGETHER.get(item).copied()
    }

    /// The selected cable's core table. Returns what was set in it.
    pub(crate) fn show_cores(&mut self, ui: &mut eframe::egui::Ui) -> Option<CoreSet> {
        use ecad_electrical::styles::cable::{colour_key, drain_key, group_key, unused_key};
        let mut set = None;
        self.cores.picked = self.core_table.selection.keys().clone();
        let yes = |on: bool| on.then(|| ecad_model::naming::words::flag_word(true).to_string());
        for e in self.core_table.show(ui, &self.cores) {
            if self.cores.asks_checks(&e) {
                continue;
            }
            match e {
                TableEvent::Export(what) => crate::workspace::export(ui, what),
                TableEvent::Button { key, col, .. } => {
                    let core = self.cores.rows.text(key, CoreColumn::Core.header());
                    set = match col {
                        UNUSED => Some(CoreSet::Prop(unused_key(&core), yes(!self.cores.is_unused(key)))),
                        DRAIN => Some(CoreSet::Prop(drain_key(&core), yes(!self.cores.drains.contains(&core)))),
                        _ => None,
                    }
                }
                TableEvent::Commit { key, col: col @ (GROUP | COLOUR), value } => {
                    let core = self.cores.rows.text(key, CoreColumn::Core.header());
                    let of = if col == GROUP { group_key(&core) } else { colour_key(&core) };
                    set = Some(CoreSet::Prop(of, Some(value.trim().to_string()).filter(|v| !v.is_empty())));
                }
                TableEvent::Commit { key, col: SIZE, value } => {
                    let cores = self.cores.meant(key).into_iter().map(|k| self.cores.rows.text(k, CoreColumn::Core.header())).collect();
                    set = Some(CoreSet::Size(cores, Some(value.trim().to_string()).filter(|v| !v.is_empty())));
                }
                TableEvent::Selected(_) => {
                    self.cores_focus = true;
                    self.core_refusal = None;
                }
                _ => {}
            }
        }
        set
    }
}

/// What was set in the Cores table; a value of none clears it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum CoreSet {
    /// One core's colour, Spare, Drain or pair or group, as `setprop` takes it: its key and the value.
    Prop(String, Option<String>),
    /// The size of these cores, by label.
    Size(Vec<String>, Option<String>),
}

/// The three panels, in their first order.
pub(crate) const PANEL_CABLES: usize = 0;
pub(crate) const PANEL_DRAWN: usize = 1;
pub(crate) const PANEL_CORES: usize = 2;
/// The cable filter's width in its panel's head.
const FILTER_W: f32 = 260.0;
/// The room of the chips, and of **Include not-drawn cables**.
const CHIPS_W: f32 = 200.0;
const NOT_DRAWN_W: f32 = 200.0;
/// The tick's author id.
pub const NOT_DRAWN: &str = "ecad.cables.include_not_drawn";
/// The room for Add to project and its note beside the filter.
const TO_PAGE_W: f32 = 400.0;
/// The room the pager takes under a table, and the cables filter's stable id (its author id).
const PAGER_H: f32 = 40.0;
pub const FILTER: &str = "ecad.cables.filter";

/// Wiring ▸ Cables as three panels, table over drawing over table: **Cables** (every cable, to pick
/// one and read its length, glands, cores used and checks), the picked cable **drawn end to end**,
/// and its **Cores**, which take the room that is left, where what is missing is filled in. The cables
/// are shown a page at a time (ten at first, set in the panel's menu). Each has the workspaces' panel
/// head ([`crate::workspace::panels::Stack`]); a cable is added, assigned, turned and gone to from the
/// ribbon. Returns where to go (a go-to cell, or a double click on a cable).
pub(crate) fn show_panels(t: &mut crate::shell::app::App, ui: &mut eframe::egui::Ui) -> Option<(ecad_model::PageId, ecad_model::Pt)> {
    use crate::workspace::panels::Stack;
    use ecad_widgets::tokens::{size, space};
    use eframe::egui;
    let s = ecad_widgets::SHELL;
    let mut go = None;
    let to_page = t.page_head(crate::reports::to_page::Whose::Cables);
    let writable = t.writable();
    let mut clicked = None;
    let Some(r) = t.dialogs.reports.as_mut() else { return go };
    let v = &mut r.cables;
    let inside = Stack::inside(ui);
    let text = |v: &CablesView, k: usize, c: CableColumn| v.source.rows.text(k, c.header());
    v.cores.writable = writable;
    let picked = v.selected();
    let cable = picked.and_then(|k| v.ids.get(k).copied());
    let mut tick = None;
    let mut together = None;
    let mut typed: Option<(CableId, CableField, String)> = None;
    // A user field typed in the table.
    let mut own: Option<(CableId, ecad_model::UserFieldNo, String)> = None;
    for (at, panel) in v.stack.order.clone().into_iter().enumerate() {
        let below = v.stack.below(panel);
        let shown = Stack::frame().show(ui, |ui| {
            ui.set_width(inside);
            match panel {
                // ---- Every cable: the table takes the room the other two leave.
                PANEL_CABLES => {
                    // The filter sits in the head's row; the counts are in the table itself.
                    let was = (v.source.find.clone(), v.source.hide_not_drawn);
                    let open = v.stack.head_with(
                        ui,
                        PANEL_CABLES,
                        tr!("devices.renumber_dialog.cables"),
                        "",
                        "",
                        FILTER_W + CHIPS_W + NOT_DRAWN_W + TO_PAGE_W + space::M,
                        |ui| {
                            ecad_widgets::control::TextEntry::new(&mut v.source.find, tr!("cables.list.search"))
                                .author_id(FILTER)
                                .placeholder(tr!("settings.later.search"))
                                .width(FILTER_W)
                                .show(ui);
                            ui.add_space(space::S);
                            // The chips read from their left, in a head laid out from its right.
                            ui.allocate_ui_with_layout(egui::vec2(CHIPS_W, size::CONTROL), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                                v.table.chip_row(ui, &v.source)
                            });
                            let mut included = !v.source.hide_not_drawn;
                            let words = tr!("reports.panel.include_not_drawn_cables");
                            let tick = ecad_widgets::prim::Checkbox::new(&mut included, words).show(ui);
                            ecad_widgets::prim::author_id(&tick, NOT_DRAWN);
                            v.source.hide_not_drawn = !included;
                            clicked = to_page.as_ref().and_then(|h| h.show(ui));
                        },
                        |ui| {
                            // How many cables a page holds: fewer leaves more room for the cores.
                            for n in PER_PAGE_CHOICES {
                                if ui.selectable_label(v.per_page == n, tr!("cables.list.n_a_page", n = n.to_string())).clicked() {
                                    v.per_page = n;
                                    ui.close();
                                }
                            }
                            ui.separator();
                        },
                    );
                    if was != (v.source.find.clone(), v.source.hide_not_drawn) {
                        if let Some(p) = &t.project {
                            let mut words = |p: &ecad_engine::Project| p.last_reports().map(|o| v.source.read_words(p.ledger.document(), &o.rows));
                            let _ = p.read(&mut t.cad.session, |p, _| words(p));
                        }
                        v.source.refresh();
                        v.table.update(&v.source, Changed::All);
                    }
                    if !open {
                        return;
                    }
                    // As tall as the page's rows and the page bar under them: the cores take the room that is left.
                    let rows = v.table.view.rows().len().clamp(1, v.per_page.max(1));
                    let h = (rows + 1) as f32 * size::ROW_TABLE + space::XS;
                    ui.allocate_ui(egui::vec2(inside, h + size::ROW_TABLE), |ui| {
                        ui.set_min_height(h);
                        let events = v.table.show(ui, &v.source);
                        if let Some((k, item)) = v.table.take_menu() {
                            crate::shell::web::open_item(ui.ctx(), v.source.info.get(k).map(|i| &i.web), item);
                        }
                        for e in events {
                            if v.source.asks_checks(&e) {
                                continue;
                            }
                            match e {
                                TableEvent::GoTo { key, .. } | TableEvent::Open(key) => go = v.gos.get(key).copied().flatten(),
                                TableEvent::Export(what) => crate::workspace::export(ui, what),
                                TableEvent::Commit { key, col, value } => {
                                    if let (Some(n), Some(k)) = (user_field(col), v.ids.get(key).copied()) {
                                        own = Some((k, n, value));
                                        continue;
                                    }
                                    let field = match col {
                                        CABLE => Some(CableField::Tag),
                                        TYPE => Some(CableField::CableType),
                                        LENGTH => Some(CableField::Length),
                                        _ => None,
                                    };
                                    if let (Some(field), Some(k)) = (field, v.ids.get(key).copied()) {
                                        typed = Some((k, field, value));
                                    }
                                }
                                TableEvent::Selected(_) => {
                                    v.cores_focus = false;
                                    v.core_refusal = None;
                                }
                                _ => {}
                            }
                        }
                    });
                }
                // ---- The picked cable, drawn end to end.
                PANEL_DRAWN => {
                    let centre = picked.map(|k| {
                        let words: Vec<String> = [text(v, k, CableColumn::Tag), text(v, k, CableColumn::Type), text(v, k, CableColumn::Length)]
                            .into_iter()
                            .filter(|w| !w.is_empty() && w != "?")
                            .collect();
                        words.join(" \u{b7} ")
                    });
                    let centre = centre.unwrap_or_default();
                    if !v.stack.head(ui, PANEL_DRAWN, tr!("cables.list.detail"), &centre, "") {
                        return;
                    }
                    let Some(k) = picked else {
                        ui.label(egui::RichText::new(tr!("cables.list.pick_a_cable")).color(ecad_widgets::color(s.text_3)));
                        return;
                    };
                    // Swap ends, Its page and Assign are in the ribbon.
                    let d = v.drawing(k);
                    crate::cables::view::show(ui, &d);
                }
                // ---- Its cores, ten a page.
                _ => {
                    let cores = v.cores.rows.keys.len();
                    let open_ends = v.cores.rows.keys.iter().filter(|k| v.cores.is_open(**k)).count();
                    let words = if picked.is_none() {
                        String::new()
                    } else if open_ends > 0 {
                        format!("{} \u{b7} {}", tr!("cables.list.n_core", n = cores as u64), tr!("cables.list.n_open", n = open_ends.to_string()))
                    } else {
                        tr!("cables.list.n_core", n = cores as u64).to_string()
                    };
                    let name = picked.map(|k| text(v, k, CableColumn::Tag)).unwrap_or_default();
                    if !v.stack.head(ui, PANEL_CORES, tr!("cables.editor.cores"), &name, &words) {
                        return;
                    }
                    // The room that is left, less the pager's line when the cores do not all fit.
                    let room = (ui.available_height() - below - space::M).max(4.0 * size::ROW_TABLE);
                    let fit = |h: f32| (((h - space::XS) / size::ROW_TABLE).floor() as usize).saturating_sub(1).max(3);
                    let per = if cores > fit(room) { fit(room - PAGER_H) } else { fit(room) };
                    if per != v.cores.per_page {
                        v.cores.per_page = per;
                        v.cores.set_page(v.cores.page);
                        v.core_table.update(&v.cores, Changed::All);
                    }
                    let pages = cores.div_ceil(per).max(1);
                    if let Some(why) = &v.core_refusal {
                        ecad_widgets::live::announce_new(ui.ctx(), "ecad.cables.cores", why);
                        ecad_widgets::prim::note(ui, why, ecad_widgets::prim::Tone::Error);
                    }
                    let h = if pages > 1 { room - PAGER_H } else { room };
                    ui.allocate_ui(egui::vec2(inside, h), |ui| {
                        ui.set_min_height(h);
                        tick = v.show_cores(ui);
                        together = v.take_together();
                    });
                    if pages > 1 {
                        let mut page = v.cores.page;
                        let (a, b) = (page * per + 1, ((page + 1) * per).min(cores));
                        let range =
                            tr!("cables.list.rows_a_b_of_n_per", a = a.to_string(), b = b.to_string(), n = cores.to_string(), per = per.to_string());
                        ui.add_space(space::S);
                        if ecad_widgets::panel::pager(ui, &mut page, pages, tr!("plc.list.prev"), tr!("plc.list.next"), &range) {
                            v.cores.set_page(page);
                            v.core_table.update(&v.cores, Changed::All);
                        }
                    }
                }
            }
        });
        v.stack.drawn(panel, shown.response.rect);
        if at + 1 < v.stack.order.len() {
            ui.add_space(space::M);
        }
    }
    v.stack.drag_line(ui);
    if let Some(click) = clicked {
        t.page_head_clicked(click);
    }
    // A core is open unless marked Spare; each tick, and a core's group, is one `setprop`.
    match (tick, cable) {
        (Some(CoreSet::Prop(key, value)), Some(cable)) => {
            let _ = t.run_value("setprop", serde_json::json!({"cable": cable.hex(), "key": key, "value": value}));
        }
        (Some(CoreSet::Size(cores, size)), Some(cable)) => t.cable_cores_sized(cable, cores, size),
        _ => {}
    }
    if let (Some(how), Some(cable)) = (together, cable) {
        t.cable_cores_together(cable, how);
    }
    // A cell typed in the table: one `cableedit`, as Properties sets that field.
    if let Some((k, n, value)) = own {
        t.run_line(&crate::workspace::detail::FieldOn::Cable(k).line(ecad_electrical::user_fields::key(n), &value));
    }
    if let Some((k, CableField::CableType, value)) = &typed {
        t.cable_type_typed(*k, value);
    } else if let Some((k, field, value)) = typed {
        let set = ecad_electrical::cables::commands::cables::CablenewParams::one(field, &value);
        t.cable_ask(k, crate::cables::editor::Ask::Edit(field, Box::new(set)));
    }
    go
}

/// The line of a page's filter that leaves out the cables not drawn.
fn drawn_alone() -> Option<FilterLine<CableColumn>> {
    let yes = FilterValue::new("yes").ok()?;
    Some(FilterLine { field: Some(CableColumn::Drawn), test: Test::Is(yes) })
}

/// A cable not drawn, in one line: `-W03  H07RN-F 4G1.5 · +CAB1 → +FIELD`.
pub(crate) fn undrawn_line(r: &ecad_electrical::reports::CableRow) -> String {
    let dash = crate::reports::report::DASH;
    let ends = format!("{} \u{2192} {}", r.planned[0].as_deref().unwrap_or(dash), r.planned[1].as_deref().unwrap_or(dash));
    let tag = r.tag.clone().unwrap_or_default();
    match &r.kind {
        Some(k) => format!("{tag}  {k} \u{b7} {ends}"),
        None => format!("{tag}  {ends}"),
    }
}

/// The wire beyond point `at` (`-M01:U1`): the number of a wire there that is not one of cable
/// `k`'s cores, else empty.
fn beyond(doc: &ecad_model::Document, k: CableId, at: &str) -> String {
    let Some((tag, label)) = at.trim().rsplit_once(':') else { return String::new() };
    let members: Vec<ecad_model::WireId> = doc.cables().get(&k).map(|c| c.cores.iter().filter_map(|m| m.wire()).collect()).unwrap_or_default();
    for c in doc.components_tagged(tag) {
        for (t, x) in doc.connection_points_of(c) {
            if x.label.as_deref() != Some(label) {
                continue;
            }
            for (w, _) in doc.ends_at(t) {
                if members.contains(&w) {
                    continue;
                }
                let n = ecad_model::connectivity::wiring::wire_number(doc, w).unwrap_or_default();
                // The wire on the far side, also when it shares the core's number (one point,
                // one net).
                if !n.is_empty() {
                    return n;
                }
            }
        }
    }
    String::new()
}

impl crate::shell::app::App {
    /// The Cables view's row of the one cable selected on a page, picked there and kept up to date, so Draw shows
    /// the panel Wiring ▸ Cables shows for it; `None` unless the selection is that one cable.
    pub(crate) fn draw_cable_row(&mut self) -> Option<usize> {
        use ecad_electrical::properties::{SectionKind, Target};
        let k = {
            let sh = self.props.lock().ok()?;
            let targets: Vec<Option<Target>> = sh.view.sections.iter().map(|s| s.target.clone()).collect();
            let first = sh.view.sections.first().filter(|s| s.kind == SectionKind::Cable)?;
            let Some(Target::Cable(k)) = first.target.clone() else { return None };
            targets.iter().all(|t| *t == Some(Target::Cable(k))).then_some(k)?
        };
        self.open_reports();
        let r = self.dialogs.reports.as_mut()?;
        r.cables_shown = true;
        let row = r.cables.ids.iter().position(|c| *c == k)?;
        if r.cables.selected() != Some(row) {
            r.cables.table.selection.set([row]);
        }
        Some(row)
    }
}
