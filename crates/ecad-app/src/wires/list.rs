//! Wiring ▸ Wires: every wire, grouped by potential (or page, cable, none), as the one table over
//! the wire report (`ReportModels::wire_table_of`). Number, potential, from, to, colour (with its bar),
//! size, wire type, page and status (a tick when fine) are read from the drawing, and Rating from
//! the kept rating results. Length is typed here (`setprop`), as in Properties. Ferrules is the ferrule the wire's
//! type names, read here and typed on the type; a dash without one. A provisional wire number is marked. The rest is changed on the wire's page.
//!
//! What is chosen here (the search, the sort, the group and the columns) is the person's own: it is in no project file and
//! changes no page. **Add to project** and **Update page** put it on a report page ([`crate::reports::to_page`]). The rows are
//! searched, sorted and grouped by the same values as a report's, so what is on screen is what the page then shows.
//!
//! **Update map:** see [`crate::reports::report`]: the copy is taken again only when the report models'
//! revision changed, and only while the tab is shown.

use ecad_electrical::checks::{About, Severity};
use ecad_electrical::reports::kept::{self, ReportModels, WireColumn};
use ecad_electrical::styles::wire::WireFrom;
use ecad_model::naming::order::Rank;
use ecad_model::objects::report::SortLine;
use ecad_model::objects::wire::WireSize;
use ecad_text_macros::{en, tr};
use ecad_widgets::prim::Tone;
use ecad_widgets::table::{Cell, Changed, Column, ColumnId, Holds, Table, TableEvent, TableSource, Width};

use crate::reports::report::{From, ReportColumns, ReportRows};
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
pub const STATUS: ColumnId = ColumnId(9);
pub(crate) const RATING: ColumnId = ColumnId(10);
pub const POTENTIAL: ColumnId = ColumnId(20);
/// Group columns, not shown. A page's is its number alone, as a report's heading is.
pub const CABLE: ColumnId = ColumnId(21);
pub(crate) const ON_PAGE: ColumnId = ColumnId(22);

/// The grouping switch (Potential, Page, Cable, None).
pub const GROUPS: [&str; 4] = ["Potential", "Page", "Cable", "None"];
/// What each of [`GROUPS`] groups by: the table's column, and a report's.
const GROUPED: [Option<(ColumnId, WireColumn)>; 4] =
    [Some((POTENTIAL, WireColumn::Potential)), Some((ON_PAGE, WireColumn::Page)), Some((CABLE, WireColumn::Cable)), None];

/// The status words.
pub const OK: &str = "ok";
pub(crate) const PROVISIONAL: &str = "provisional";
pub const CHECK: &str = "check";

/// What a Wires tab column shows.
#[derive(Debug, Clone, Copy)]
enum Shows {
    /// The wire report's column, as the report gives it.
    Report(WireColumn),
    /// The wire report's column, marked when the number is provisional.
    Marked(WireColumn),
    /// The ferrule its wire type names, else a dash.
    Ferrules,
    /// The row's status.
    Status,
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
            Shows::Ferrules => en!("wires.detail.ferrules"),
            Shows::Status => en!("cables.list.status"),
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
            Shows::Ferrules => Some(WireColumn::Ferrule),
            Shows::Colour => Some(WireColumn::Colour),
            Shows::Size => Some(WireColumn::CrossSection),
            Shows::WireType => Some(WireColumn::WireType),
            Shows::Length => Some(WireColumn::Length),
            Shows::Status | Shows::Rating => None,
        }
    }

    fn holds(self) -> Holds {
        match self {
            Shows::Marked(_) => Holds::Item,
            Shows::Status => Holds::Checks,
            Shows::Report(WireColumn::Page) => Holds::Page,
            _ => Holds::Own,
        }
    }

    /// Where its cells come from.
    fn from(self) -> From {
        match self {
            Shows::Report(c) => From::Header(c.header()),
            Shows::Marked(_) | Shows::Ferrules | Shows::Status | Shows::Colour | Shows::Size | Shows::WireType | Shows::Rating | Shows::Length => {
                From::Derived
            }
        }
    }
}

/// The Wires tab's columns, in order: each one's id, what it shows, its width and whether it sorts.
const SHOWN: [(ColumnId, Shows, Width, bool); 12] = [
    (WIRE, Shows::Marked(WireColumn::WireNumber), Width::Initial(120.0), true),
    (POTENTIAL, Shows::Report(WireColumn::Potential), Width::Initial(90.0), true),
    (FROM, Shows::Report(WireColumn::From), Width::Initial(260.0), true),
    (TO, Shows::Report(WireColumn::To), Width::Initial(260.0), true),
    (COLOUR, Shows::Colour, Width::Initial(150.0), true),
    (SIZE, Shows::Size, Width::Initial(150.0), true),
    (WIRE_TYPE, Shows::WireType, Width::Initial(180.0), true),
    (RATING, Shows::Rating, Width::Initial(90.0), true),
    (FERRULES, Shows::Ferrules, Width::Initial(140.0), true),
    (LENGTH, Shows::Length, Width::Initial(90.0), true),
    (STATUS, Shows::Status, Width::Initial(150.0), true),
    (PAGE, Shows::Report(WireColumn::Page), Width::Remainder, true),
];

/// The columns that show a field, for its display name (Settings ▸ Checks).
const FIELDS: [(ColumnId, ecad_model::objects::fields::FieldId); 4] = {
    use ecad_model::objects::fields::FieldId as F;
    [(WIRE, F::WireNumber), (POTENTIAL, F::WirePotential), (COLOUR, F::WireColours), (SIZE, F::WireSize)]
};

/// The report's columns the tab, its right panel and Potentials read.
const READ: [WireColumn; 12] = [
    WireColumn::WireNumber,
    WireColumn::Potential,
    WireColumn::From,
    WireColumn::To,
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
    SHOWN.iter().find(|(c, ..)| *c == id).and_then(|(_, shows, ..)| shows.column())
}

/// The columns the grouping reads, not shown.
const HIDDEN: [(ColumnId, Shows); 1] = [(CABLE, Shows::Report(WireColumn::Cable))];

pub fn columns() -> Vec<Column> {
    let column = |id: ColumnId, shows: Shows, width| match shows {
        Shows::Length => Column::set(id.0, shows.title(), width),
        Shows::Colour | Shows::Size | Shows::WireType => Column::pick(id.0, shows.title(), width),
        _ => Column::read(id.0, shows.title(), width),
    };
    SHOWN.iter().map(|(id, shows, width, _)| column(*id, *shows, *width).holds(shows.holds())).collect()
}

/// The wire report as a table source.
#[derive(Debug)]
pub struct WiresSource {
    cols: Vec<Column>,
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
    /// The potentials' names.
    names: std::collections::BTreeMap<ecad_model::PotentialId, String>,
    /// The wire types and colours there are to pick from.
    offers: crate::settings::potential_wire::Offers,
    /// The ferrule each row's wire type names.
    pub ferrules: Vec<Option<String>>,
    /// The project can be changed here: a length is a field, else read text.
    pub writable: bool,
    pub rating: RatingCopy,
    /// The worst check on each row's wire; `None` while the checks are being read.
    worst: Option<Vec<Option<Severity>>>,
}

impl Default for WiresSource {
    fn default() -> Self {
        Self {
            cols: columns(),
            rows: ReportRows::default(),
            ids: Vec::new(),
            pages: Vec::new(),
            cut: Vec::new(),
            taken: Vec::new(),
            names: Default::default(),
            offers: Default::default(),
            words: Vec::new(),
            ferrules: Vec::new(),
            writable: false,
            rating: RatingCopy::default(),
            worst: None,
        }
    }
}

/// Where a row's wire takes its type, colour and size from.
#[derive(Debug, Clone, Default)]
struct Taken {
    from: [Option<WireFrom>; 3],
    wire_type: Option<ecad_model::StyleRef>,
    /// A cable's core, whose size and colour are the cable's.
    core: bool,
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

    /// The size of row `k`'s wire, with its unit when it is one.
    pub(crate) fn size(&self, k: usize) -> String {
        let text = self.rows.text(k, WireColumn::CrossSection.header());
        WireSize::parse(&text).map_or(text, |s| s.shown())
    }

    /// The severity of the worst check on row `k`'s wire.
    fn worst(&self, k: usize) -> Option<Severity> {
        self.worst.as_ref().and_then(|w| w.get(k).copied().flatten())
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
    /// The cell of `value` in `col` of row `k`: picked here, but for a cable's core.
    fn picked(&self, k: usize, col: ColumnId, value: &str) -> Cell {
        let said = self.said(k, col, value);
        if self.is_picked_here(k, col) { Cell::Input(said) } else { Cell::Text(said) }
    }

    /// What row `k` says that no report does: its rating and status, in lower case.
    fn words_on_screen(&self, k: usize) -> String {
        let words = ecad_widgets::table::Words::default();
        [RATING, STATUS].map(|c| self.derived(k, c).text(&words).to_lowercase()).join("\u{1f}")
    }
}

impl ReportColumns for WiresSource {
    fn rows(&self) -> &ReportRows {
        &self.rows
    }
    fn from(&self, col: ColumnId) -> From {
        let shows = SHOWN.iter().map(|(id, shows, ..)| (*id, *shows)).chain(HIDDEN).find(|(id, _)| *id == col);
        shows.map_or(From::Derived, |(_, shows)| shows.from())
    }
    fn derived(&self, k: usize, col: ColumnId) -> Cell {
        // The report says which of its columns apply to the wire.
        if report_column(col).and_then(|c| self.rows.get(k, c.header())).is_some_and(|c| c.not_applicable) {
            return Cell::NotApplicable;
        }
        match col {
            WIRE if self.provisional(k) => Cell::Provisional(self.rows.text(k, WireColumn::WireNumber.header())),
            WIRE => self.rows.cell(k, WireColumn::WireNumber.header()),
            ON_PAGE => Cell::Text(self.pages.get(k).cloned().unwrap_or_default()),
            // The colour's bar, then its code; a value the report marks stays as the report gives it.
            COLOUR => {
                let code = self.rows.text(k, WireColumn::Colour.header());
                match super::colour::swatch(&code) {
                    Some(c) => Cell::Colour(c.list().collect(), self.said(k, COLOUR, &code)),
                    None => self.picked(k, COLOUR, &code),
                }
            }
            SIZE => self.picked(k, SIZE, &self.size(k)),
            WIRE_TYPE => self.picked(k, WIRE_TYPE, crate::text::label(&self.rows.text(k, WireColumn::WireType.header()))),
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
            // An error of its rating says what it is; any other error Checks has on the wire comes before the rest.
            STATUS if self.worst(k) == Some(Severity::Error) && !self.rating(k).is_some_and(|r| r.fails()) => {
                Cell::Badge(tr!("checks.list.error").to_lowercase(), Tone::Error)
            }
            // The worst rating row in words.
            STATUS if let Some((w, fails)) = self.rating(k).and_then(|r| r.status().map(|w| (w, r.fails()))) => {
                Cell::Badge(w, if fails { Tone::Error } else { Tone::Warning })
            }
            STATUS if self.provisional(k) => Cell::Badge(crate::text::label(PROVISIONAL).into(), Tone::Provisional),
            STATUS if self.rows.flag(k).is_some() || self.worst(k) == Some(Severity::Warning) => {
                Cell::Badge(crate::text::label(CHECK).into(), Tone::Warning)
            }
            // Nothing found yet is not a pass.
            STATUS if self.worst.is_none() => Cell::Empty,
            // Fine is a tick; anything else says what in words.
            STATUS => Cell::Badge("\u{2713}".into(), Tone::Ok),
            _ => Cell::Empty,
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
    fn is_picked_here(&self, k: usize, _: ColumnId) -> bool {
        self.writable && self.taken.get(k).is_some_and(|t| !t.core)
    }
    fn picks(&self, k: usize, col: ColumnId) -> ecad_widgets::pick::PickList {
        use crate::settings::potentials as p;
        let Some(t) = self.taken.get(k) else { return Default::default() };
        let of = t.wire_type.as_ref().map(ecad_model::StyleRef::text);
        let size = WireSize::parse(&self.rows.text(k, WireColumn::CrossSection.header()));
        let col = match col {
            WIRE_TYPE => p::WIRE_TYPE,
            COLOUR => p::COLOUR,
            _ => p::SMALLEST_SIZE,
        };
        // What it has by hand; one its potential brings is the blank choice.
        let by_hand = |part: usize| t.from[part] == Some(WireFrom::Hand);
        let own = match col {
            p::COLOUR => by_hand(1).then(|| self.rows.text(k, WireColumn::Colour.header())),
            _ => size.filter(|_| by_hand(2)).map(|s| s.shown()),
        };
        self.offers.of_wire(col, of.as_deref(), size, own.unwrap_or_default())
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

/// A value of a wire set in the table, not yet written.
#[derive(Debug, Clone, PartialEq)]
pub struct Typed {
    pub row: usize,
    pub col: ColumnId,
    pub wire: ecad_model::WireId,
    /// Empty for none of its own: a type, colour or size is its potential's again.
    pub value: String,
}

impl Typed {
    /// The command line that writes it.
    pub(crate) fn line(&self) -> Result<String, crate::error::AppError> {
        use ecad_electrical::properties::commands::{Setprop, SetpropParams};
        let value = Some(self.value.trim().to_string()).filter(|v| !v.is_empty());
        let key = match self.col {
            WIRE_TYPE => return super::taken::type_line(self.wire, value),
            COLOUR => "colours",
            SIZE => "size",
            _ => "length",
        };
        ecad_engine::commands::line::<Setprop>(&SetpropParams::wire(self.wire, key, value)).map_err(crate::error::AppError::from)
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
    /// What the worst checks were read at: the project's serial, its change count, the checks' and this copy's.
    checked: Option<(u64, u64, u64, u64)>,
    /// The wire to pick once its row is there (Show row).
    pub(crate) pending_select: Vec<ecad_model::WireId>,
    /// How many times the copy was taken (tests: the update map).
    pub copies: u64,
    /// The pages that show a wire list, and what each shows.
    pub pages: Pages<WireColumn>,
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
            checked: None,
            copies: 0,
            pages: Default::default(),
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
        self.source.rows.take(o.wire_table_of(&READ));
        // The wires in number order, sorted once.
        let wires = o.wires();
        self.source.cols = crate::reports::report::named_columns(columns(), &FIELDS, o.field_names());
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
            core: ecad_model::connectivity::wiring::is_core(doc, w.conductor),
        };
        self.source.taken = wires.iter().map(|w| taken(w)).collect();
        self.source.names = doc.settings().wiring.potentials.iter().map(|p| (p.id, p.name.to_string())).collect();
        self.source.offers = crate::settings::potential_wire::Offers::read(doc);
        self.copies += 1;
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
        // Every column shown is no choice: the page then has the wire list's own.
        let shown = self.table.columns_shown(&self.source);
        let hides = SHOWN.iter().any(|(id, shows, ..)| shows.column().is_some() && !shown.contains(id));
        let columns: Vec<WireColumn> = if hides { shown.iter().filter_map(|id| report_column(*id)).collect() } else { Vec::new() };
        OnScreen {
            search: self.table.query.trim().to_string(),
            filter: Vec::new(),
            sort,
            group: GROUPED.get(self.group).copied().flatten().map(|(_, c)| Some(c)),
            columns: Some(columns).filter(|c| !c.is_empty()),
        }
    }

    /// What of the choices no page can show, since only the screen has it: the search finds a wire by its rating or status, or
    /// the list is sorted by one. In words. One pass over the rows shown.
    pub(crate) fn left_out(&self) -> Vec<String> {
        let mut out = Vec::new();
        let low = self.table.query.trim().to_lowercase();
        let only_here = |k: &usize| !self.source.words.get(*k).is_some_and(|w| w.contains(&low));
        if !low.is_empty() && self.table.view.visible_keys().iter().any(only_here) {
            out.push(tr!("reports.to_page.found_by_rating_or_status").to_string());
        }
        if let Some((_, shows, ..)) =
            self.table.view.sort().and_then(|(col, _)| SHOWN.iter().find(|(c, ..)| *c == col && report_column(col).is_none()))
        {
            out.push(tr!("reports.to_page.sorted_by_screen_only", column = crate::text::label(shows.title()).to_string()));
        }
        out
    }

    /// The page whose choices are nearest to the list's, and how they differ; `None` when a page shows the list as it is, or
    /// no page does. The grouping the list opens with is no choice of the person's, so it alone is no difference.
    pub fn differs(&self) -> Option<(&ListPage<WireColumn>, Vec<Aspect>)> {
        let (page, how) = self.pages.nearest(&self.chosen(), |a| self.group_picked || *a != Aspect::Group)?;
        (!how.is_empty()).then_some((page, how))
    }

    /// Read the worst check on each wire again after a change to the checks or the rows, for Status.
    pub(crate) fn sync_checks(&mut self, serial: u64, changed: u64, p: &ecad_engine::Project) {
        let key = (serial, p.change_count(), changed, self.copies);
        if self.checked == Some(key) {
            return;
        }
        let Some(kept) = p.kept_checks() else { return };
        self.checked = Some(key);
        let doc = p.ledger.document();
        let worst = ecad_electrical::checks::shown::Worst::new(doc, kept.rows());
        let now = Some(self.source.ids.iter().map(|w| worst.on(doc, About::Wire(*w))).collect());
        if self.source.worst != now {
            self.source.worst = now;
            self.table.update(&self.source, Changed::All);
        }
    }

    /// Bring the rating copy up to date and patch the Status cells of the re-checked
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

    /// The footer's counts: wires, provisional numbers, rows with a check.
    pub fn counts(&self) -> (usize, usize, usize) {
        let keys = &self.source.rows.keys;
        let prov = keys.iter().filter(|k| self.source.provisional(**k)).count();
        let flagged = keys.iter().filter(|k| self.source.rows.flag(**k).is_some()).count();
        (keys.len(), prov, flagged)
    }

    /// Draw the table. Returns where to go (a double-click or a read cell's go-to), and what was set in it.
    pub fn show(&mut self, ui: &mut eframe::egui::Ui) -> (Option<(ecad_model::PageId, ecad_model::Pt)>, Option<Typed>) {
        let (mut go, mut typed) = (None, None);
        for e in self.table.show(ui, &self.source) {
            match e {
                TableEvent::GoTo { key, .. } | TableEvent::Open(key) => go = self.gos.get(key).copied().flatten(),
                TableEvent::Export(what) => crate::workspace::export(ui, what),
                TableEvent::Commit { key, col, value } => typed = self.source.ids.get(key).map(|w| Typed { row: key, col, wire: *w, value }),
                _ => {}
            }
        }
        (go, typed)
    }
}
