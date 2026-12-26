//! Wiring ▸ Wires: every wire, grouped by potential (or page, cable, none), as the one table over
//! the wire report (`ReportModels::wire_table_of`). Number, potential, from, to, colour (with its bar),
//! size, wire type, page and status (a tick when fine) are read from the drawing, and Rating from
//! the kept rating results. Length is typed here (`setprop`), as in Properties. Ferrules is the ferrule the wire's
//! type names, read here and typed on the type; a dash without one. A provisional wire number is marked. The rest is changed on the wire's page.
//!
//! **Update map:** see [`crate::reports::report`]: the copy is taken again only when the report models'
//! revision changed, and only while the tab is shown.

use ecad_electrical::reports::kept::{ReportModels, WireColumn};
use ecad_text_macros::{en, tr};
use ecad_widgets::prim::Tone;
use ecad_widgets::table::{Cell, Changed, Column, ColumnId, Table, TableEvent, TableSource, Width};

use crate::reports::report::{From, ReportColumns, ReportRows};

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
pub(crate) const WIRE_TYPE: ColumnId = ColumnId(5);
pub const FERRULES: ColumnId = ColumnId(6);
pub const LENGTH: ColumnId = ColumnId(7);
pub const PAGE: ColumnId = ColumnId(8);
pub const STATUS: ColumnId = ColumnId(9);
pub(crate) const RATING: ColumnId = ColumnId(10);
pub const POTENTIAL: ColumnId = ColumnId(20);
/// Group columns, not shown.
pub const CABLE: ColumnId = ColumnId(21);
pub(crate) const ON_PAGE: ColumnId = ColumnId(22);

/// The grouping switch (Potential, Page, Cable, None).
pub const GROUPS: [&str; 4] = ["Potential", "Page", "Cable", "None"];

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
    /// The wire report's cross-section, as a number with its unit.
    Size,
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
            Shows::Rating => en!("cables.detail.rating"),
            Shows::Length => en!("cables.editor.length"),
        }
    }

    /// Where its cells come from.
    fn from(self) -> From {
        match self {
            Shows::Report(c) => From::Header(c.header()),
            Shows::Marked(_) | Shows::Ferrules | Shows::Status | Shows::Colour | Shows::Size | Shows::Rating | Shows::Length => From::Derived,
        }
    }
}

/// The Wires tab's columns, in order: each one's id, what it shows, its width and whether it sorts.
const SHOWN: [(ColumnId, Shows, Width, bool); 12] = [
    (WIRE, Shows::Marked(WireColumn::WireNumber), Width::Initial(120.0), true),
    (POTENTIAL, Shows::Report(WireColumn::Potential), Width::Initial(90.0), true),
    (FROM, Shows::Report(WireColumn::From), Width::Initial(260.0), true),
    (TO, Shows::Report(WireColumn::To), Width::Initial(260.0), true),
    (COLOUR, Shows::Colour, Width::Initial(110.0), true),
    (SIZE, Shows::Size, Width::Initial(110.0), true),
    (WIRE_TYPE, Shows::Report(WireColumn::WireType), Width::Initial(110.0), true),
    (RATING, Shows::Rating, Width::Initial(90.0), true),
    (FERRULES, Shows::Ferrules, Width::Initial(140.0), true),
    (LENGTH, Shows::Length, Width::Initial(90.0), true),
    (PAGE, Shows::Report(WireColumn::Page), Width::Initial(76.0), true),
    (STATUS, Shows::Status, Width::Remainder, true),
];

/// The columns that show a field, for its display name (Settings ▸ Checks).
const FIELDS: [(ColumnId, ecad_model::objects::fields::FieldId); 4] = {
    use ecad_model::objects::fields::FieldId as F;
    [(WIRE, F::WireNumber), (POTENTIAL, F::WirePotential), (COLOUR, F::WireColours), (SIZE, F::WireSize)]
};

/// The report's columns the tab, its right panel and Potentials read.
const READ: [WireColumn; 10] = [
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
];

/// The columns the grouping reads, not shown.
const HIDDEN: [(ColumnId, Shows); 1] = [(CABLE, Shows::Report(WireColumn::Cable))];

pub fn columns() -> Vec<Column> {
    let column = |id: ColumnId, shows: Shows, width| match shows {
        Shows::Length => Column::set(id.0, shows.title(), width),
        _ => Column::read(id.0, shows.title(), width),
    };
    SHOWN.iter().map(|(id, shows, width, _)| column(*id, *shows, *width)).collect()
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
    /// Each row's run length in metres; the outer `None`: a busbar's run, which has no length to cut.
    pub lengths: Vec<Option<Option<f64>>>,
    /// The ferrule each row's wire type names.
    pub ferrules: Vec<Option<String>>,
    /// The project can be changed here: a length is a field, else read text.
    pub writable: bool,
    pub rating: RatingCopy,
}

impl Default for WiresSource {
    fn default() -> Self {
        Self {
            cols: columns(),
            rows: ReportRows::default(),
            ids: Vec::new(),
            pages: Vec::new(),
            lengths: Vec::new(),
            ferrules: Vec::new(),
            writable: false,
            rating: RatingCopy::default(),
        }
    }
}

impl WiresSource {
    /// Whether row `k`'s number is provisional.
    pub fn provisional(&self, k: usize) -> bool {
        ecad_model::naming::tag::provisional(&self.rows.text(k, WireColumn::WireNumber.header())).is_some_and(|(_, n)| n > 0)
    }

    /// Row `k`'s rating result.
    pub fn rating(&self, k: usize) -> Option<&ecad_electrical::circuits::circuit::Rating> {
        self.ids.get(k).and_then(|c| self.rating.results.get(&ecad_electrical::circuits::RatedSubject::Wire(*c)))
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
        match col {
            WIRE if self.provisional(k) => Cell::Provisional(self.rows.text(k, WireColumn::WireNumber.header())),
            WIRE => self.rows.cell(k, WireColumn::WireNumber.header()),
            ON_PAGE => Cell::Text(self.pages.get(k).cloned().unwrap_or_default()),
            // The colour's bar, then its code; a value the report marks stays as the report gives it.
            COLOUR => {
                let code = self.rows.text(k, WireColumn::Colour.header());
                match crate::workspace::detail::swatch(&code) {
                    Some((solid, dashes)) => Cell::Colour(std::iter::once(solid).chain(dashes).collect(), code),
                    None => self.rows.cell(k, WireColumn::Colour.header()),
                }
            }
            SIZE => match self.rows.text(k, WireColumn::CrossSection.header()).trim().parse::<f64>() {
                Ok(mm2) => Cell::Number(mm2, "mm\u{b2}"),
                Err(_) => self.rows.cell(k, WireColumn::CrossSection.header()),
            },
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
                None => Cell::read(crate::reports::report::DASH),
            },
            LENGTH => match self.lengths.get(k).copied().flatten() {
                Some(m) if self.writable => {
                    Cell::Input(m.map(|m| format!("{} m", ecad_model::geometry::units::number_text(m, ""))).unwrap_or_default())
                }
                Some(Some(m)) => Cell::Number(m, "m"),
                _ => Cell::Empty,
            },
            // The worst rating row in words.
            STATUS if let Some((w, fails)) = self.rating(k).and_then(|r| r.status().map(|w| (w, r.fails()))) => {
                Cell::Badge(w, if fails { Tone::Error } else { Tone::Warning })
            }
            STATUS if self.provisional(k) => Cell::Badge(crate::text::label(PROVISIONAL).into(), Tone::Provisional),
            STATUS if self.rows.flag(k).is_some() => Cell::Badge(crate::text::label(CHECK).into(), Tone::Warning),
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
}

/// A run length typed in the table, not yet written.
#[derive(Debug, Clone, PartialEq)]
pub struct TypedLength {
    pub row: usize,
    pub wire: ecad_model::WireId,
    pub value: String,
}

/// The Wires tab's state.
#[derive(Debug)]
pub struct WiresView {
    pub source: WiresSource,
    pub table: Table<usize>,
    /// The grouping (index into [`GROUPS`]).
    pub group: usize,
    /// Where each row's wire is drawn (its go-to).
    pub gos: Vec<Option<(ecad_model::PageId, ecad_model::Pt)>>,
    /// Whether each row's colour and cross-section are its own, overriding its wire type's (the
    /// right panel's hints: "set here" or "from wire type").
    pub own: Vec<(bool, bool)>,
    seen: Option<(u64, u64)>,
    /// How many times the copy was taken (tests: the update map).
    pub copies: u64,
}

impl Default for WiresView {
    fn default() -> Self {
        let mut table = Table::new("ecad.lists.wires", "wires");
        table.toolbar = false;
        table.empty = tr!("reports.panel.no_wires_yet");
        Self { source: WiresSource::default(), table, group: 0, gos: Vec::new(), own: Vec::new(), seen: None, copies: 0 }
    }
}

impl WiresView {
    /// Bring the copy up to date (only when the models were worked out again).
    pub fn sync(&mut self, serial: u64, o: &ReportModels, writable: bool) {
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
        self.source.cols = crate::reports::report::named_columns(columns(), &FIELDS, o.field_names());
        self.gos = o.wires().iter().map(|w| w.go).collect();
        // The rows are in number order, so a new number moves them: the same wires stay selected.
        let was = std::mem::replace(&mut self.source.ids, o.wires().iter().map(|w| w.conductor).collect());
        if was != self.source.ids && !self.table.selection.is_empty() {
            let now: std::collections::BTreeMap<_, _> = self.source.ids.iter().enumerate().map(|(k, w)| (*w, k)).collect();
            self.table.selection.remap(|k| was.get(k).and_then(|w| now.get(w)).copied());
        }
        self.source.pages = o.wires().iter().map(|w| w.page.as_ref().map(|p| p.page.clone()).unwrap_or_default()).collect();
        self.source.lengths = o.wires().iter().map(|w| w.busbar.is_none().then(|| w.length.map(|q| q.0 as f64 / 1000.0))).collect();
        self.source.ferrules = o.wires().iter().map(|w| w.ferrule.clone()).collect();
        self.own = o.wires().iter().map(|w| (w.colour_own, w.cross_section_own)).collect();
        self.copies += 1;
        self.table.update(&self.source, Changed::All);
        self.apply_group();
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
        self.apply_group();
    }

    fn apply_group(&mut self) {
        let by = match self.group {
            0 => Some(POTENTIAL),
            1 => Some(ON_PAGE),
            2 => Some(CABLE),
            _ => None,
        };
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

    /// Draw the table. Returns where to go (a double-click or a read cell's go-to), and the row and wire whose length was
    /// typed.
    pub fn show(&mut self, ui: &mut eframe::egui::Ui) -> (Option<(ecad_model::PageId, ecad_model::Pt)>, Option<TypedLength>) {
        let (mut go, mut typed) = (None, None);
        for e in self.table.show(ui, &self.source) {
            match e {
                TableEvent::GoTo { key, .. } | TableEvent::Open(key) => go = self.gos.get(key).copied().flatten(),
                TableEvent::Export(what) => crate::workspace::export(ui, what),
                TableEvent::Commit { key, col: LENGTH, value } => typed = self.source.ids.get(key).map(|w| TypedLength { row: key, wire: *w, value }),
                _ => {}
            }
        }
        (go, typed)
    }
}
