//! Wiring ▸ Wires: every wire, grouped by potential (or page, cable, none), as the one table over
//! the wire report (`ReportModels::wire_table_of`). Number, potential, wire type, colour (with its bar), size and length are set
//! here, on one row or on all that are picked ([`super::set`]); what a wire has from its potential says so. A cable's core has
//! its type, colour and size from the cable, and its cells lead there. From, to, page and status (a tick when fine) are read
//! from the drawing, and Rating from the kept rating results. Ferrules is the ferrule the wire's type names, read here and typed
//! on the type; a dash without one. A provisional wire number is marked.
//!
//! What is chosen here (the search, the sort, the group and the columns) is the person's own: it is in no project file and
//! changes no page. **Add to project** and **Update page** put it on a report page ([`crate::reports::to_page`]). The rows are
//! searched, sorted and grouped by the same values as a report's, so what is on screen is what the page then shows.
//!
//! **Update map:** see [`crate::reports::report`]: the copy is taken again only when the report models'
//! revision changed, and only while the tab is shown.

use super::set::Typed;
use crate::checks::column::Checked as _;
use ecad_electrical::checks::About;
use ecad_electrical::reports::kept::{self, ReportModels, WireColumn};
use ecad_electrical::styles::wire::WireFrom;
use ecad_model::Word as _;
use ecad_model::naming::order::Rank;
use ecad_model::objects::report::SortLine;
use ecad_model::objects::wire::WireSize;
use ecad_text_macros::{en, tr};
use ecad_widgets::prim::Tone;
use ecad_widgets::table::{Cell, Changed, Column, ColumnId, Holds, Table, TableEvent, TableSource, Width};

use crate::reports::report::{From, ReportColumns, ReportRows, user_cell, user_columns, user_field};
use crate::reports::to_page::{Aspect, ListPage, OnScreen, Pages};

/// A copy of the kept rating results (`Checks::rating`), patched by subject: at the
/// next epoch only the subjects the update re-checked are copied again.
#[derive(Debug, Default)]
pub struct RatingCopy {
    pub results: std::collections::BTreeMap<ecad_electrical::circuits::RatedSubject, ecad_electrical::circuits::circuit::Rating>,
    seen: Option<(u64, u64)>,
    /// Full copies and patches (tests: the update map).
    pub copies: u64,
    pub patches: u64,
    /// The methods the project's rating table has rows for.
    pub methods: Vec<&'static str>,
    /// The volt drop from the supply to the selected one, with the project and change count it is of.
    from_supply: Option<((u64, u64), ecad_electrical::circuits::RatedSubject, Option<super::rating::FromSupply>)>,
    /// What the temperature inside the selected wire's enclosure rests on, in words.
    heat: Option<(ecad_electrical::circuits::RatedSubject, String)>,
}

impl RatingCopy {
    /// Bring the volt drop from the supply up to date, for the selected one alone.
    pub(crate) fn sync_from_supply(&mut self, serial: u64, p: &mut ecad_engine::Project, s: Option<ecad_electrical::circuits::RatedSubject>) {
        let key = (serial, p.change_count());
        if self.from_supply.as_ref().map(|(k, on, _)| (*k, *on)) == s.map(|s| (key, s)) {
            return;
        }
        self.from_supply = s.map(|s| {
            let d = p.from_supply(s);
            (key, s, d.map(|d| super::rating::FromSupply::of(p.ledger.document(), d)))
        });
        // A cable is rated at the air of its run, never at an enclosure's.
        self.heat = s.and_then(|s| {
            let ecad_electrical::circuits::RatedSubject::Wire(w) = s else { return None };
            let f = p.power(|doc, view| ecad_electrical::panel::heat_facts::of_wire(doc, view.tree(), w))?;
            Some((s, crate::power::heat_form::rests_on(&f)?))
        });
    }

    /// What the temperature inside the enclosure of `s` rests on, if it is the selected one.
    pub(crate) fn heat_of(&self, s: ecad_electrical::circuits::RatedSubject) -> Option<String> {
        self.heat.as_ref().filter(|(on, _)| *on == s).map(|(_, words)| words.clone())
    }

    /// The volt drop from the supply to `s`, if it is the selected one.
    pub(crate) fn drop_from_supply(&self, s: ecad_electrical::circuits::RatedSubject) -> Option<super::rating::FromSupply> {
        self.from_supply.as_ref().filter(|(_, on, _)| *on == s).and_then(|(.., d)| d.clone())
    }

    /// Bring the copy up to date. Returns the subjects copied again, or `None` for a full copy.
    pub fn sync(&mut self, serial: u64, kept: &ecad_electrical::circuits::kept::Kept) -> Option<Vec<ecad_electrical::circuits::RatedSubject>> {
        if self.methods != kept.methods {
            self.methods = kept.methods.clone();
        }
        match self.seen {
            Some((s, e)) if s == serial && e == kept.epoch => Some(Vec::new()),
            Some((s, e)) if s == serial && e + 1 == kept.epoch => {
                self.seen = Some((serial, kept.epoch));
                self.patches += 1;
                let v: Vec<_> = kept.last.iter().copied().collect();
                for subj in &v {
                    match kept.results.get(subj) {
                        Some(r) => self.results.insert(*subj, r.clone()),
                        None => self.results.remove(subj),
                    };
                }
                Some(v)
            }
            _ => {
                self.seen = Some((serial, kept.epoch));
                self.copies += 1;
                self.results = kept.results.clone();
                None
            }
        }
    }
}

pub const WIRE: ColumnId = ColumnId(0);
pub const FROM: ColumnId = ColumnId(1);
pub const TO: ColumnId = ColumnId(2);
pub const COLOUR: ColumnId = ColumnId(3);
pub const SIZE: ColumnId = ColumnId(4);
pub const WIRE_TYPE: ColumnId = ColumnId(5);
pub const FERRULES: ColumnId = ColumnId(6);
pub const LENGTH: ColumnId = ColumnId(7);
pub const PAGE: ColumnId = ColumnId(8);
pub(crate) const RATING: ColumnId = ColumnId(10);
pub const POTENTIAL: ColumnId = ColumnId(20);
/// The columns of [`MORE`]; the list can be grouped by the cable too.
pub const FROM_DEVICE: ColumnId = ColumnId(11);
pub const FROM_LOCATION: ColumnId = ColumnId(12);
pub const TO_DEVICE: ColumnId = ColumnId(13);
pub const TO_LOCATION: ColumnId = ColumnId(14);
pub const CORE: ColumnId = ColumnId(15);
pub const CABLE: ColumnId = ColumnId(21);
/// A group column, not shown. A page's is its number alone, as a report's heading is.
pub(crate) const ON_PAGE: ColumnId = ColumnId(22);

/// The grouping switch (Potential, Page, Cable, None).
pub const GROUPS: [&str; 4] = ["Potential", "Page", "Cable", "None"];
/// What each of [`GROUPS`] groups by: the table's column, and a report's.
const GROUPED: [Option<(ColumnId, WireColumn)>; 4] =
    [Some((POTENTIAL, WireColumn::Potential)), Some((ON_PAGE, WireColumn::Page)), Some((CABLE, WireColumn::Cable)), None];

/// What a Wires tab column shows.
#[derive(Debug, Clone, Copy)]
enum Shows {
    /// The wire report's column, as the report gives it.
    Report(WireColumn),
    /// The wire report's column, marked when the number is provisional.
    Marked(WireColumn),
    /// The wire report's potential, picked here.
    Potential,
    /// The ferrule its wire type names, else a dash.
    Ferrules,
    /// The wire report's colour, with its swatch.
    Colour,
    /// The wire report's cross-section, with its unit and where it comes from.
    Size,
    /// The wire's type, and where it comes from.
    WireType,
    /// What the wire may carry, from its rating.
    Rating,
    /// Its run length in metres, typed here.
    Length,
}

impl Shows {
    /// The column's title: a wire report column's header, or the tab's own.
    fn title(self) -> &'static str {
        match self {
            Shows::Report(c) | Shows::Marked(c) => c.header(),
            Shows::Potential => WireColumn::Potential.header(),
            Shows::Ferrules => en!("wires.detail.ferrules"),
            Shows::Colour => WireColumn::Colour.header(),
            Shows::Size => WireColumn::CrossSection.header(),
            Shows::WireType => WireColumn::WireType.header(),
            Shows::Rating => en!("cables.detail.rating"),
            Shows::Length => en!("cables.editor.length"),
        }
    }

    /// The report column it is; `None` for what only the screen shows.
    fn column(self) -> Option<WireColumn> {
        match self {
            Shows::Report(c) | Shows::Marked(c) => Some(c),
            Shows::Potential => Some(WireColumn::Potential),
            Shows::Ferrules => Some(WireColumn::Ferrule),
            Shows::Colour => Some(WireColumn::Colour),
            Shows::Size => Some(WireColumn::CrossSection),
            Shows::WireType => Some(WireColumn::WireType),
            Shows::Length => Some(WireColumn::Length),
            Shows::Rating => None,
        }
    }

    fn holds(self) -> Holds {
        match self {
            Shows::Marked(_) => Holds::Item,
            Shows::Report(WireColumn::Page) => Holds::Page,
            _ => Holds::Own,
        }
    }

    /// Where its cells come from.
    fn from(self) -> From {
        match self {
            Shows::Report(c) => From::Header(c.header()),
            _ => From::Derived,
        }
    }
}

/// The Wires tab's columns, in order: each one's id, what it shows, its width and whether it sorts.
const SHOWN: [(ColumnId, Shows, Width, bool); 11] = [
    (WIRE, Shows::Marked(WireColumn::WireNumber), Width::Initial(100.0), true),
    (POTENTIAL, Shows::Potential, Width::Initial(90.0), true),
    (FROM, Shows::Report(WireColumn::From), Width::Initial(220.0), true),
    (TO, Shows::Report(WireColumn::To), Width::Initial(220.0), true),
    (COLOUR, Shows::Colour, Width::Initial(150.0), true),
    (SIZE, Shows::Size, Width::Initial(150.0), true),
    (WIRE_TYPE, Shows::WireType, Width::Initial(160.0), true),
    (RATING, Shows::Rating, Width::Initial(90.0), true),
    (FERRULES, Shows::Ferrules, Width::Initial(120.0), true),
    (LENGTH, Shows::Length, Width::Initial(90.0), true),
    (PAGE, Shows::Report(WireColumn::Page), Width::Remainder, true),
];

/// The columns a list can have besides, off until they are ticked, each with its width.
const MORE: [(ColumnId, WireColumn, f32); 6] = [
    (FROM_DEVICE, WireColumn::FromDevice, 110.0),
    (FROM_LOCATION, WireColumn::FromLocation, 130.0),
    (TO_DEVICE, WireColumn::ToDevice, 110.0),
    (TO_LOCATION, WireColumn::ToLocation, 130.0),
    (CABLE, WireColumn::Cable, 90.0),
    (CORE, WireColumn::Core, 70.0),
];

/// The columns that show a field, for its display name (Settings ▸ Checks).
const FIELDS: [(ColumnId, ecad_model::objects::fields::FieldId); 4] = {
    use ecad_model::objects::fields::FieldId as F;
    [(WIRE, F::WireNumber), (POTENTIAL, F::WirePotential), (COLOUR, F::WireColours), (SIZE, F::WireSize)]
};

/// The report's columns the tab, its right panel and Potentials read, beside the user fields.
const READ: [WireColumn; 16] = [
    WireColumn::WireNumber,
    WireColumn::Potential,
    WireColumn::From,
    WireColumn::FromDevice,
    WireColumn::FromLocation,
    WireColumn::To,
    WireColumn::ToDevice,
    WireColumn::ToLocation,
    WireColumn::Colour,
    WireColumn::CrossSection,
    WireColumn::WireType,
    WireColumn::Page,
    WireColumn::Cable,
    WireColumn::Core,
    WireColumn::Length,
    WireColumn::Ferrule,
];

/// The report column that table column `id` shows, if a report has it.
fn report_column(id: ColumnId) -> Option<WireColumn> {
    if let Some(n) = user_field(id) {
        return Some(WireColumn::User(n));
    }
    let more = || MORE.iter().find(|(c, ..)| *c == id).map(|(_, column, _)| *column);
    SHOWN.iter().find(|(c, ..)| *c == id).map_or_else(more, |(_, shows, ..)| shows.column())
}

/// The columns, with the user fields of a wire that have a name in `names`, ticked where they are wanted.
pub fn columns(names: &crate::reports::report::Names, lists: &crate::reports::report::Lists) -> Vec<Column> {
    let column = |id: ColumnId, shows: Shows, width| match shows {
        Shows::Marked(_) | Shows::Length => Column::set(id.0, shows.title(), width),
        // The one its cell shows can be picked for the other rows picked.
        Shows::Potential => Column::pick(id.0, shows.title(), width).retyped(),
        Shows::Colour | Shows::Size | Shows::WireType => Column::pick(id.0, shows.title(), width),
        _ => Column::read(id.0, shows.title(), width),
    };
    let mut cols: Vec<Column> = SHOWN.iter().map(|(id, shows, width, _)| column(*id, *shows, *width).holds(shows.holds())).collect();
    // Before its page.
    let at = cols.len().saturating_sub(1);
    let own = user_columns(ecad_model::objects::fields::Object::Wire, names, Some(lists));
    let more = MORE.iter().map(|(id, c, width)| Column::read(id.0, c.header(), Width::Initial(*width)).off_until_ticked());
    cols.splice(at..at, more.chain(own).chain([crate::checks::column::column()]));
    crate::reports::report::named_columns(cols, &FIELDS, names)
}

/// The wire report as a table source.
#[derive(Debug)]
pub struct WiresSource {
    cols: Vec<Column>,
    /// What a user field with a list offers.
    lists: crate::reports::report::Lists,
    pub rows: ReportRows,
    /// Each row's conductor, and the rating results.
    pub ids: Vec<ecad_model::WireId>,
    /// Each row's page (its number as shown), from the row's place; empty without one.
    pub pages: Vec<String>,
    /// Whether each row is a wire to cut, with a length to type; a busbar's run has none.
    pub cut: Vec<bool>,
    /// Each row's words for the search ([`ReportModels::wire_words`]); read while there is a search, else empty.
    words: Vec<String>,
    /// Where each row's wire takes its type, colour and size from.
    taken: Vec<Taken>,
    /// The potentials as they stand in the project, for the list to pick one from.
    potentials: Vec<String>,
    /// The potentials' names.
    names: std::collections::BTreeMap<ecad_model::PotentialId, String>,
    /// The wire types and colours there are to pick from.
    offers: crate::settings::potential_wire::Offers,
    /// The types of wire of the libraries that are on.
    pub(crate) library_types: std::sync::Arc<Vec<crate::library::types::LibraryType>>,
    /// The ferrule each row's wire type names.
    pub ferrules: Vec<Option<String>>,
    /// The project can be changed here: what is set on a wire is a field, else read text.
    pub writable: bool,
    pub rating: RatingCopy,
    checks: crate::checks::column::RowChecks,
}

impl crate::checks::column::Checked for WiresSource {
    crate::checks::column::kept!();
    fn about(&self, key: usize) -> Vec<About> {
        self.ids.get(key).map(|w| About::Wire(*w)).into_iter().collect()
    }
}

impl Default for WiresSource {
    fn default() -> Self {
        Self {
            cols: columns(&Default::default(), &Default::default()),
            lists: Default::default(),
            rows: ReportRows::default(),
            ids: Vec::new(),
            pages: Vec::new(),
            cut: Vec::new(),
            taken: Vec::new(),
            potentials: Vec::new(),
            names: Default::default(),
            offers: Default::default(),
            library_types: Default::default(),
            words: Vec::new(),
            ferrules: Vec::new(),
            writable: false,
            rating: RatingCopy::default(),
            checks: Default::default(),
        }
    }
}

/// Where a row's wire takes its type, colour and size from.
#[derive(Debug, Clone, Default)]
struct Taken {
    from: [Option<WireFrom>; 3],
    wire_type: Option<ecad_model::StyleRef>,
    /// The cable it is a core of, whose type, colour and size it has.
    core: Option<CoreOf>,
}

/// The core of a cable that a wire is.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct CoreOf {
    pub(crate) cable: ecad_model::CableId,
    /// The core, by its mark or its place in the cable, and the cable's tag.
    core: String,
    tag: String,
}

impl CoreOf {
    /// `Core 1 of -W1`.
    pub(crate) fn named(&self) -> String {
        tr!("wires.set.core_of", core = self.core.clone(), cable = self.tag.clone())
    }
}

impl WiresSource {
    /// `value`, which is in `col` of row `k`, with where it comes from ([`super::taken`]); empty for none.
    pub(crate) fn said(&self, k: usize, col: ColumnId, value: &str) -> String {
        if value.trim().is_empty() {
            return String::new();
        }
        let part = [WIRE_TYPE, COLOUR, SIZE].iter().position(|c| *c == col);
        let from = part.and_then(|i| self.taken.get(k)?.from[i]);
        super::taken::said(value, from, |p| self.names.get(&p).cloned().unwrap_or_default())
    }

    /// The cable whose core row `k` is.
    pub(crate) fn core(&self, k: usize) -> Option<&CoreOf> {
        self.taken.get(k)?.core.as_ref()
    }

    pub(crate) fn number(&self, k: usize) -> String {
        self.rows.text(k, WireColumn::WireNumber.header())
    }

    pub(crate) fn potential(&self, k: usize) -> String {
        self.rows.text(k, WireColumn::Potential.header())
    }

    pub(crate) fn colour(&self, k: usize) -> String {
        self.rows.text(k, WireColumn::Colour.header())
    }

    /// The type, colour or size of row `k` with where it comes from: its potential, by hand, or the
    /// cable it is a core of: `BK (-W1)`.
    pub(crate) fn shown(&self, k: usize, col: ColumnId) -> String {
        let value = match col {
            WIRE_TYPE => crate::text::label(&self.rows.text(k, WireColumn::WireType.header())).to_string(),
            COLOUR => self.colour(k),
            _ => self.size(k),
        };
        match self.core(k) {
            Some(c) if col == WIRE_TYPE || value.trim().is_empty() => c.named(),
            Some(c) => format!("{value} ({})", c.tag),
            None => self.said(k, col, &value),
        }
    }

    /// Whether `col` of row `k` is set here: a cable's core has its type, colour and size from the cable, a busbar's run has none
    /// of them, and a core has no number while the project does not number cores.
    pub(crate) fn takes(&self, k: usize, col: ColumnId) -> bool {
        let applies = || !report_column(col).and_then(|c| self.rows.get(k, c.header())).is_some_and(|c| c.not_applicable);
        self.writable
            && match col {
                WIRE | POTENTIAL => applies(),
                WIRE_TYPE | COLOUR | SIZE => applies() && self.taken.get(k).is_some_and(|t| t.core.is_none()),
                LENGTH => applies() && self.cut.get(k) == Some(&true),
                _ if user_field(col).is_some() => true,
                _ => false,
            }
    }

    /// What row `k` has of its own in `col`, as its list's items say it; empty for what its potential gives.
    pub(crate) fn now(&self, k: usize, col: ColumnId) -> String {
        let Some(t) = self.taken.get(k) else { return String::new() };
        let by_hand = |part: usize| t.from[part] == Some(WireFrom::Hand);
        match col {
            POTENTIAL => self.potential(k),
            WIRE_TYPE if by_hand(0) => t.wire_type.as_ref().map(ecad_model::StyleRef::text).unwrap_or_default(),
            COLOUR if by_hand(1) => self.colour(k),
            SIZE if by_hand(2) => self.size(k),
            _ => String::new(),
        }
    }

    /// The size of row `k`'s wire, with its unit when it is one.
    pub(crate) fn size(&self, k: usize) -> String {
        let text = self.rows.text(k, WireColumn::CrossSection.header());
        WireSize::parse(&text).map_or(text, |s| s.shown())
    }

    /// Whether row `k`'s number is provisional.
    pub fn provisional(&self, k: usize) -> bool {
        ecad_model::naming::tag::provisional(&self.rows.text(k, WireColumn::WireNumber.header())).is_some_and(|(_, n)| n > 0)
    }

    /// Row `k`'s rating result.
    pub fn rating(&self, k: usize) -> Option<&ecad_electrical::circuits::circuit::Rating> {
        self.ids.get(k).and_then(|c| self.rating.results.get(&ecad_electrical::circuits::RatedSubject::Wire(*c)))
    }
}

impl WiresSource {
    /// The cell of the type, colour or size of row `k`: picked here, or leading to the cable whose core it is.
    fn picked(&self, k: usize, col: ColumnId) -> Cell {
        let said = self.shown(k, col);
        match self.takes(k, col) {
            true => Cell::Input(said),
            false if self.core(k).is_some() => Cell::go(said),
            false => Cell::Text(said),
        }
    }

    /// The report's cell of `c` in row `k`, a field where it is set here; what the report marks keeps its mark.
    fn set_here(&self, k: usize, col: ColumnId, c: WireColumn) -> Cell {
        match self.rows.cell(k, c.header()) {
            Cell::Text(t) if self.takes(k, col) => Cell::Input(t),
            Cell::Empty if self.takes(k, col) => Cell::Input(String::new()),
            cell => cell,
        }
    }

    /// What row `k` says that no report does: its rating and its checks, in lower case.
    fn words_on_screen(&self, k: usize) -> String {
        let words = ecad_widgets::table::Words::default();
        [RATING, crate::checks::column::CHECKS].map(|c| self.derived(k, c).text(&words).to_lowercase()).join("\u{1f}")
    }
}

impl ReportColumns for WiresSource {
    fn rows(&self) -> &ReportRows {
        &self.rows
    }
    fn from(&self, col: ColumnId) -> From {
        match MORE.iter().find(|(id, ..)| *id == col) {
            Some((_, c, _)) => From::Header(c.header()),
            None => SHOWN.iter().find(|(id, ..)| *id == col).map_or(From::Derived, |(_, shows, ..)| shows.from()),
        }
    }
    fn derived(&self, k: usize, col: ColumnId) -> Cell {
        if matches!(col, WIRE_TYPE | SIZE) && self.core(k).is_some() {
            return self.picked(k, col);
        }
        // The report says which of its columns apply to the wire.
        if report_column(col).and_then(|c| self.rows.get(k, c.header())).is_some_and(|c| c.not_applicable) {
            return Cell::NotApplicable;
        }
        match col {
            WIRE if self.provisional(k) => Cell::Provisional(self.rows.text(k, WireColumn::WireNumber.header())),
            WIRE => self.set_here(k, WIRE, WireColumn::WireNumber),
            POTENTIAL => self.set_here(k, POTENTIAL, WireColumn::Potential),
            ON_PAGE => Cell::Text(self.pages.get(k).cloned().unwrap_or_default()),
            // The colour's bar, then its code; a value the report marks stays as the report gives it.
            COLOUR => match super::colour::swatch(&self.colour(k)) {
                Some(c) => Cell::Colour(c.list().collect(), self.shown(k, COLOUR)),
                None => self.picked(k, COLOUR),
            },
            SIZE | WIRE_TYPE => self.picked(k, col),
            // What it may carry, in the tone of its worst rating row.
            RATING => match self.rating(k).and_then(|r| r.iz.map(|iz| (iz, r.fails(), r.status().is_some()))) {
                Some((iz, fails, issue)) => Cell::Badge(
                    format!("{} A", ecad_model::geometry::units::number_text((iz * 10.0).round() / 10.0, "")),
                    if fails {
                        Tone::Error
                    } else if issue {
                        Tone::Warning
                    } else {
                        Tone::Ok
                    },
                ),
                None => Cell::Empty,
            },
            FERRULES => match self.ferrules.get(k).cloned().flatten() {
                Some(part) => Cell::Text(part),
                None => Cell::Empty,
            },
            // Its own, else its cable's, as on a report.
            LENGTH => {
                let m = self.rows.text(k, WireColumn::Length.header()).trim().parse::<f64>().ok();
                match (self.cut.get(k) == Some(&true), m) {
                    (true, m) if self.writable => {
                        Cell::Input(m.map(|m| format!("{} m", ecad_model::geometry::units::number_text(m, ""))).unwrap_or_default())
                    }
                    (true, Some(m)) => Cell::Number(m, "m"),
                    _ => Cell::Empty,
                }
            }
            crate::checks::column::CHECKS => self.checks_cell(k),
            _ => user_cell(col, self.writable, |n| self.rows.text(k, WireColumn::User(n).header())).unwrap_or(Cell::Empty),
        }
    }
}

impl TableSource for WiresSource {
    type Key = usize;
    fn columns(&self) -> &[Column] {
        &self.cols
    }
    fn keys(&self) -> &[usize] {
        &self.rows.keys
    }
    fn contains(&self, key: usize) -> bool {
        key < self.rows.rows.len()
    }
    fn cell(&self, key: usize, col: ColumnId) -> Cell {
        crate::reports::report::cell(self, key, col)
    }
    fn is_picked_here(&self, k: usize, col: ColumnId) -> bool {
        self.takes(k, col)
    }
    fn is_marked_set(&self, k: usize, col: ColumnId) -> bool {
        self.takes(k, col)
    }
    fn is_for_all_picked(&self, _: ColumnId) -> bool {
        true
    }
    fn leads(&self, k: usize, col: ColumnId) -> bool {
        col == COLOUR && self.core(k).is_some()
    }
    fn picks(&self, k: usize, col: ColumnId) -> ecad_widgets::pick::PickList {
        use crate::settings::potentials as p;
        if user_field(col).is_some() {
            return crate::reports::report::user_picks(&self.lists, ecad_model::objects::fields::Object::Wire, col);
        }
        let Some(t) = self.taken.get(k) else { return Default::default() };
        if col == POTENTIAL {
            use ecad_widgets::pick::{PickItem, PickList};
            let one = |text: &str, value: &str| PickItem { text: text.into(), value: value.into(), ..PickItem::default() };
            let names = self.potentials.iter().map(|n| one(n, n));
            let items = std::iter::once(one(tr!("cables.editor.none"), "")).chain(names).collect();
            return PickList { items, find: tr!("settings.potential_wire.find").into(), ..PickList::default() };
        }
        let own = self.now(k, col);
        let of = t.wire_type.as_ref().map(ecad_model::StyleRef::text);
        let size = WireSize::parse(&self.rows.text(k, WireColumn::CrossSection.header()));
        let col = match col {
            WIRE_TYPE => p::WIRE_TYPE,
            COLOUR => p::COLOUR,
            _ => p::SMALLEST_SIZE,
        };
        // What it has by hand; one its potential brings is the blank choice.
        let mut list = self.offers.of_wire(col, of.as_deref(), size, own);
        if col == p::WIRE_TYPE {
            crate::library::types::add(&mut list, &self.library_types);
        }
        list
    }
    fn chips(&self) -> &[&'static str] {
        crate::reports::report::MARKED
    }
    fn chip(&self, k: usize, _: usize) -> bool {
        self.rows.is_marked(k)
    }
    fn own_words(&self) -> bool {
        true
    }
    /// The wire's words as a report's search reads them, then what only the screen shows.
    fn words(&self, key: usize) -> String {
        let mut words = self.words.get(key).cloned().unwrap_or_default();
        words.push_str(&self.words_on_screen(key));
        words
    }
    /// By the value a report sorts by.
    fn rank(&self, key: usize, col: ColumnId) -> Option<Rank> {
        let c = report_column(col)?;
        Some(self.rows.get(key, c.header()).map_or(Rank::Text(String::new()), |cell| kept::wire_rank(c, cell)))
    }
}

/// The Wires tab's state.
#[derive(Debug)]
pub struct WiresView {
    pub source: WiresSource,
    pub table: Table<usize>,
    /// The grouping (index into [`GROUPS`]).
    pub group: usize,
    /// Whether the person picked the grouping, or it is the one the list opens with.
    group_picked: bool,
    /// Where each row's wire is drawn (its go-to).
    pub gos: Vec<Option<(ecad_model::PageId, ecad_model::Pt)>>,
    seen: Option<(u64, u64)>,
    /// The wire to pick once its row is there (Show row).
    pub(crate) pending_select: Vec<ecad_model::WireId>,
    /// How many times the copy was taken (tests: the update map).
    pub copies: u64,
    /// The pages that show a wire list, and what each shows.
    pub pages: Pages<WireColumn>,
    /// What is said of the rows picked.
    pub(super) said: super::set::Picked,
}

/// What a click in the table asked for.
#[derive(Debug, Default)]
pub struct Did {
    /// Go to where a wire is drawn (a double-click or a read cell's go-to).
    pub go: Option<(ecad_model::PageId, ecad_model::Pt)>,
    /// What was set.
    pub typed: Option<Typed>,
    /// Go to the cable whose core a wire is.
    pub cable: Option<ecad_model::CableId>,
}

impl Default for WiresView {
    fn default() -> Self {
        let mut table = Table::new("ecad.lists.wires", "wires");
        table.toolbar = false;
        table.empty = tr!("wires.list.no_wires_yet");
        Self {
            source: WiresSource::default(),
            table,
            group: 0,
            group_picked: false,
            gos: Vec::new(),
            pending_select: Vec::new(),
            seen: None,
            copies: 0,
            pages: Default::default(),
            said: Default::default(),
        }
    }
}

impl WiresView {
    /// Bring the copy up to date (only when the models were worked out again).
    pub fn sync(&mut self, serial: u64, doc: &ecad_model::Document, o: &ReportModels, writable: bool) {
        self.read(serial, doc, o, writable);
        let want: std::collections::BTreeSet<_> = std::mem::take(&mut self.pending_select).into_iter().collect();
        if !want.is_empty() {
            let found: Vec<usize> = self.source.ids.iter().enumerate().filter(|(_, w)| want.contains(w)).map(|(k, _)| k).collect();
            self.table.go_to(&self.source, &found);
        }
    }

    fn read(&mut self, serial: u64, doc: &ecad_model::Document, o: &ReportModels, writable: bool) {
        if self.source.writable != writable {
            self.source.writable = writable;
            self.table.update(&self.source, Changed::All);
        }
        let key = (serial, o.build_id);
        if self.seen == Some(key) {
            return;
        }
        self.seen = Some(key);
        let own = ecad_model::UserFieldNo::ALL.iter().map(|n| WireColumn::User(*n));
        self.source.rows.take(o.wire_table_of(&READ.into_iter().chain(own).collect::<Vec<_>>()));
        // The wires in number order, sorted once.
        let wires = o.wires();
        self.source.lists = crate::reports::report::lists(doc);
        self.source.cols = columns(o.field_names(), &self.source.lists);
        self.gos = wires.iter().map(|w| w.go).collect();
        // The rows are in number order, so a new number moves them: the same wires stay selected.
        let was = std::mem::replace(&mut self.source.ids, wires.iter().map(|w| w.conductor).collect());
        if was != self.source.ids && !self.table.selection.is_empty() {
            let now: std::collections::BTreeMap<_, _> = self.source.ids.iter().enumerate().map(|(k, w)| (*w, k)).collect();
            self.table.selection.remap(|k| was.get(k).and_then(|w| now.get(w)).copied());
        }
        self.source.words.clear();
        self.read_words(doc, o);
        self.source.pages = wires.iter().map(|w| w.page.as_ref().map(|p| p.page.clone()).unwrap_or_default()).collect();
        self.source.cut = wires.iter().map(|w| w.busbar.is_none()).collect();
        self.source.ferrules = wires.iter().map(|w| w.ferrule.clone()).collect();
        let taken = |w: &ecad_electrical::reports::WireRow| Taken {
            from: w.taken,
            wire_type: w.wire_type.as_ref().map(|(id, _)| id.clone()),
            core: doc.cables_of(w.conductor).first().map(|c| CoreOf { cable: *c, core: w.as_core.core.clone(), tag: w.cable.clone() }),
        };
        self.source.taken = wires.iter().map(|w| taken(w)).collect();
        self.source.potentials = doc.settings().wiring.potentials.iter().map(|p| p.name.to_string()).collect();
        self.source.names = doc.settings().wiring.potentials.iter().map(|p| (p.id, p.name.to_string())).collect();
        self.source.offers = crate::settings::potential_wire::Offers::read(doc);
        self.copies += 1;
        self.source.checks.copied();
        self.table.update(&self.source, Changed::All);
        self.apply_group();
    }

    /// Read the words the search looks in, while there is a search and the copy is of `o`.
    fn read_words(&mut self, doc: &ecad_model::Document, o: &ReportModels) {
        let of_o = self.seen.is_some_and(|(_, build)| build == o.build_id);
        if of_o && self.wants_words() {
            self.source.words = o.wires().into_iter().map(|w| o.wire_words(doc, w)).collect();
        }
    }

    /// Whether there is a search whose words are not read yet.
    pub(crate) fn wants_words(&self) -> bool {
        !self.table.query.trim().is_empty() && self.source.words.len() != self.source.ids.len()
    }

    /// Read the words for a search that was typed now ([`WiresView::wants_words`]).
    pub(crate) fn search(&mut self, doc: &ecad_model::Document, o: &ReportModels) {
        self.read_words(doc, o);
    }

    /// What is chosen on the list now, as a report has it.
    pub fn chosen(&self) -> OnScreen<WireColumn> {
        let sort = self
            .table
            .view
            .sort()
            .and_then(|(col, dir)| Some(SortLine { field: report_column(col)?, descending: dir == ecad_widgets::table::Dir::Desc }));
        // The columns the list opens with are no choice: the page then has the wire list's own.
        let shown = self.table.columns_shown(&self.source);
        let hides = SHOWN.iter().any(|(id, shows, ..)| shows.column().is_some() && !shown.contains(id));
        let more = MORE.iter().any(|(id, ..)| shown.contains(id));
        let columns: Vec<WireColumn> = if hides || more { shown.iter().filter_map(|id| report_column(*id)).collect() } else { Vec::new() };
        OnScreen {
            search: self.table.query.trim().to_string(),
            filter: Vec::new(),
            sort,
            group: GROUPED.get(self.group).copied().flatten().map(|(_, c)| Some(c)),
            columns: Some(columns).filter(|c| !c.is_empty()),
        }
    }

    /// What of the choices no page can show, since only the screen has it: the search finds a wire by its rating or checks, or
    /// the list is sorted by one. In words. One pass over the rows shown.
    pub(crate) fn left_out(&self) -> Vec<String> {
        let mut out = Vec::new();
        let low = self.table.query.trim().to_lowercase();
        let only_here = |k: &usize| !self.source.words.get(*k).is_some_and(|w| w.contains(&low));
        if !low.is_empty() && self.table.view.visible_keys().iter().any(only_here) {
            out.push(tr!("reports.to_page.found_by_rating_or_checks").to_string());
        }
        let sorted = self.table.view.sort().filter(|(col, _)| report_column(*col).is_none());
        if let Some(column) = sorted.and_then(|(col, _)| self.source.cols.iter().find(|c| c.id == col)) {
            out.push(tr!("reports.to_page.sorted_by_screen_only", column = crate::text::label(&column.title).to_string()));
        }
        out
    }

    /// The page whose choices are nearest to the list's, and how they differ; `None` when a page shows the list as it is, or
    /// no page does. The grouping the list opens with is no choice of the person's, so it alone is no difference.
    pub fn differs(&self) -> Option<(&ListPage<WireColumn>, Vec<Aspect>)> {
        let (page, how) = self.pages.nearest(&self.chosen(), |a| self.group_picked || *a != Aspect::Group)?;
        (!how.is_empty()).then_some((page, how))
    }

    /// Bring the rating copy up to date and patch the Rating cells of the re-checked
    /// wires only.
    pub fn sync_rating(&mut self, serial: u64, kept: &ecad_electrical::circuits::kept::Kept) {
        match self.source.rating.sync(serial, kept) {
            None => self.table.update(&self.source, Changed::All),
            Some(v) if v.is_empty() => {}
            Some(v) => {
                let rows: Vec<usize> = self
                    .source
                    .ids
                    .iter()
                    .enumerate()
                    .filter(|(_, c)| v.contains(&ecad_electrical::circuits::RatedSubject::Wire(**c)))
                    .map(|(k, _)| k)
                    .collect();
                if !rows.is_empty() {
                    self.table.update(&self.source, Changed::Keys(rows));
                }
            }
        }
    }

    /// Forget the copy (shown again, reload).
    pub fn invalidate(&mut self) {
        self.seen = None;
        self.table.reset();
    }

    /// Group by [`GROUPS`]`[i]`.
    pub fn set_group(&mut self, i: usize) {
        self.group = i.min(GROUPS.len() - 1);
        self.group_picked = true;
        self.apply_group();
    }

    fn apply_group(&mut self) {
        let by = GROUPED.get(self.group).copied().flatten().map(|(col, _)| col);
        self.table.view.set_group(&self.source, by);
    }

    /// The selected wire's row.
    pub fn selected(&self) -> Option<usize> {
        self.table.selection.cursor().or_else(|| self.table.selection.keys().iter().next().copied())
    }

    /// The wires of every selected row.
    pub fn picked(&self) -> Vec<ecad_model::WireId> {
        self.table.selection.keys().iter().filter_map(|k| self.source.ids.get(*k).copied()).collect()
    }

    /// The footer's counts: wires, provisional numbers.
    pub fn counts(&self) -> (usize, usize) {
        let keys = &self.source.rows.keys;
        (keys.len(), keys.iter().filter(|k| self.source.provisional(**k)).count())
    }

    /// Draw the table. Returns what was asked for in it.
    pub fn show(&mut self, ui: &mut eframe::egui::Ui) -> Did {
        let mut did = Did::default();
        for e in self.table.show(ui, &self.source) {
            if self.source.asks_checks(&e) {
                continue;
            }
            match e {
                TableEvent::GoTo { key, .. } if self.source.core(key).is_some() => did.cable = self.source.core(key).map(|c| c.cable),
                TableEvent::GoTo { key, .. } | TableEvent::Open(key) => did.go = self.gos.get(key).copied().flatten(),
                TableEvent::Export(what) => crate::workspace::export(ui, what),
                TableEvent::Commit { key, col, value } => did.typed = Some(self.typed(key, col, value)),
                _ => {}
            }
        }
        did
    }
}
