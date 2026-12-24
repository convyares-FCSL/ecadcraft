//! Checks as a column set: severity, message, object,
//! page (a go-to) and the fix buttons.
//!
//! **Update map.** The source is a copy of the project's kept checks list (its `ChecksView` keeps
//! it from each transaction's effects) and the report models' checks. It is copied again only when
//! their revision moved; the copy is compared with the last one, only a row that differs has its
//! identity worked out, and only rows that appeared or went are patched in the table. Every other commit: nothing. Full rebuild
//! only on first show, a new project or a changed Show filter.

use ecad_text_macros::{en, tr};
use std::collections::HashMap;
use std::hash::{Hash, Hasher};

use ecad_widgets::prim::Tone;
use ecad_widgets::table::{Align, Cell, Changed, Column, ColumnId, TableSource, Width};
use {ecad_electrical::checks::Fix, ecad_electrical::checks::Kind, ecad_electrical::checks::Severity};

use crate::checks::panel::{self as cp, Row};

/// A row's identity: a hash of what the check says, and which of identical rows it is.
pub(crate) type CheckKey = (u64, u32);

pub(crate) const SEVERITY: ColumnId = ColumnId(0);
pub(crate) const MESSAGE: ColumnId = ColumnId(1);
pub const OBJECT: ColumnId = ColumnId(2);
pub const PAGE: ColumnId = ColumnId(3);
pub const FIX: ColumnId = ColumnId(4);
/// Ignore, or Put back on an ignored row.
pub const IGNORE: ColumnId = ColumnId(5);
/// Why a row is ignored, in the place of the fixes while the ignored rows show.
pub const REASON: ColumnId = ColumnId(6);
/// The chip that shows the ignored rows ([`TableSource::apart`]).
pub const IGNORED_CHIP: usize = 3;

/// The columns: of the open rows, or of the ignored ones.
pub fn columns(ignored: bool) -> Vec<Column> {
    let last = if ignored {
        [Column::read(REASON.0, en!("checks.list.reason"), Width::Initial(260.0)), Column::read(IGNORE.0, "", Width::Initial(84.0))]
    } else {
        [Column::read(FIX.0, en!("checks.list.fix"), Width::Initial(150.0)).align(Align::Right), Column::read(IGNORE.0, "", Width::Initial(84.0))]
    };
    let mut cols = vec![
        Column::read(SEVERITY.0, en!("checks.list.severity"), Width::Initial(72.0)).groupable(),
        Column::read(MESSAGE.0, en!("checks.list.message"), Width::Remainder).groupable(),
        Column::read(OBJECT.0, en!("checks.list.object"), Width::Initial(110.0)).groupable(),
        Column::read(PAGE.0, en!("cables.detail.page"), Width::Initial(96.0)).groupable(),
    ];
    cols.extend(last);
    cols
}

/// Whether a check's row shows a count rather than a place (`12 wires`): the kind's `count` flag in
/// `checks::check_kinds!`.
pub(crate) fn count_row(k: Kind) -> bool {
    k.is_count()
}

/// The button labels of a fix.
pub fn fix_names(f: Fix) -> Vec<String> {
    if let Some(two) = cp::pair(f) {
        return two.iter().map(|s| (*s).to_string()).collect();
    }
    if let Fix::PartTwice(_, _, sum) = f {
        let merge = sum.map(|q| tr!("checks.list.merge_quantity", qty = q.to_string()));
        return merge.into_iter().chain([crate::text::label(cp::REMOVE_REPEAT).to_string()]).collect();
    }
    if let Fix::Panel(p) = f {
        return p.labels();
    }
    vec![
        match f {
            Fix::Join(_) => tr!("checks.panel.join"),
            Fix::NumberThem => crate::text::label(cp::NUMBER_THEM),
            Fix::UpdateStarters => crate::text::label(cp::UPDATE_FROM_LIBRARY),
            Fix::Finalise => crate::text::label(cp::FINALISE),
            Fix::UseContext(..) => crate::text::label(cp::USE_CONTEXT),
            Fix::SetDesignation(_, ecad_electrical::locations::designations::Aspect::Location) => crate::text::label(cp::SET_LOCATION),
            Fix::SetDesignation(_, ecad_electrical::locations::designations::Aspect::Function) => crate::text::label(cp::SET_FUNCTION),
            Fix::ShowDesignations => crate::text::label(cp::SHOW_IN_SETTINGS),
            Fix::ShowReports | Fix::ShowCables => tr!("checks.panel.show_2"),
            Fix::OpenStandards(_) => crate::text::label(cp::GO_TO_STANDARDS),
            Fix::OfferDrawn(_) => crate::text::label(cp::OFFER),
            Fix::RenumberStrip(_) => crate::text::label(cp::RENUMBER_STRIP),
            Fix::SetCores(_) => crate::text::label(cp::SET_CORES),
            Fix::NextFreeCore(_) => crate::text::label(cp::NEXT_FREE_CORE),
            Fix::JumperBarAcrossPartition(..) | Fix::JumperBarOrphan(..) => crate::text::label(cp::REMOVE),
            Fix::MoveTable(_) => crate::text::label(cp::MOVE_TABLE),
            Fix::MainSymbol(_) => crate::text::label(cp::MAKE_MAIN_SYMBOL),
            Fix::RenumberPage(_) => crate::text::label(cp::RENUMBER_PAGE),
            Fix::Page(f) => f.label(),
            // Named by `PanelFix::labels` above.
            Fix::Panel(_) => "",
            Fix::MoveToNextFree(_) => crate::text::label(cp::MOVE_NEXT_FREE),
            Fix::MoveToNewPosition(_) => crate::text::label(cp::MOVE_NEW_POSITION),
            Fix::LevelMissing(..) => crate::text::label(cp::DROP_MISSING_LEVELS),
            Fix::FuseDevices => crate::text::label(cp::MAKE_STRIP_POSITION),
            // The pairs are in `cp::pair`.
            Fix::Plc(_, ecad_electrical::plc::PlcFix::Unracked) => crate::text::label(cp::PUT_IN_RACK),
            Fix::Plc(..) => crate::text::label(cp::MOVE_TO_FREE_SLOT),
            Fix::ConnectorNextPin(_) => crate::text::label(cp::MOVE_NEXT_FREE),
            Fix::SetPins(..) => crate::text::label(cp::SET_PINS),
            Fix::PlaceMates(..) => crate::text::label(cp::PLACE_MATES),
            Fix::UseArticle(..) => crate::text::label(cp::USE_FOR_ALL),
            // Named above.
            Fix::PartTwice(..) => crate::text::label(cp::REMOVE_REPEAT),
            Fix::DropMissingFor(..) => crate::text::label(cp::REMOVE),
            Fix::ChoosePart(_) => tr!("checks.panel.choose_part"),
            Fix::ShowRating(_) => tr!("checks.list.show_rating"),
            Fix::UseSize(..) => tr!("checks.list.use_the_larger_size"),
            Fix::PickCableType(..) => tr!("cables.editor.change_cable_type"),
            Fix::SetBasis(..) => tr!("checks.list.use_datasheet"),
            Fix::ClearProtectedBy(_) => tr!("checks.list.clear_protected_by"),
            Fix::ChooseRatingTable => tr!("checks.list.go_to_rating_defaults"),
            Fix::ShowRatedWires => tr!("checks.panel.show_2"),
            // Two buttons, named by `cp::pair`.
            Fix::CoreOpen(..) => crate::text::label(cp::MARK_SPARE),
            Fix::EditTitleBlock(..) => crate::text::label(cp::EDIT_BLOCK),
            Fix::ClearPageSheet(_) => crate::text::label(cp::CLEAR_PAGE_SHEET),
            // The pairs are in `cable_manager::pair`.
            Fix::AssignCable(_) | Fix::UseDrawing(..) | Fix::ShowCableField(..) => crate::cables::manager::single(f),
            Fix::ShowPower(_) => tr!("checks.list.show_in_power"),
            Fix::ShowHeat(_) => tr!("checks.list.show_in_heat"),
            Fix::ChooseHeatTransfer(_) => tr!("checks.list.choose_heat_transfer"),
            Fix::OpenPowerStandards => tr!("checks.list.open_standards_power"),
            Fix::OpenPotentials => tr!("checks.list.open_potentials"),
        }
        .to_string(),
    ]
}

/// The checks' rows as a table source.
#[derive(Debug)]
pub struct ChecksSource {
    cols: Vec<Column>,
    /// The rows in book order, and the key of each at the same place.
    rows: Vec<Row>,
    keys: Vec<CheckKey>,
    /// Where each key's row is.
    places: HashMap<CheckKey, usize>,
    /// Row identities worked out by the last [`ChecksSource::set`] (tests: only the rows that differ).
    pub identified: usize,
    /// Fix buttons are offered (the project can be written).
    pub fixes: bool,
}

impl Default for ChecksSource {
    fn default() -> Self {
        Self { cols: columns(false), rows: Vec::new(), keys: Vec::new(), places: HashMap::new(), identified: 0, fixes: true }
    }
}

/// How far down the old rows the same row is looked for: past the rows that went from between two that stay.
const LOOK_AHEAD: usize = 32;

fn identity(r: &Row) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    format!("{:?}|{:?}|{:?}|{:?}|{}|{:?}", r.check.kind, r.check.page, r.check.at, r.check.object, r.check.which(), r.check.fix).hash(&mut h);
    r.locator.hash(&mut h);
    r.ignored.hash(&mut h);
    h.finish()
}

impl ChecksSource {
    /// The row of `key`.
    pub fn row(&self, key: CheckKey) -> Option<&Row> {
        self.rows.get(self.place(key)?)
    }

    /// Where the row of `key` is in the book order.
    pub fn place(&self, key: CheckKey) -> Option<usize> {
        self.places.get(&key).copied()
    }

    /// The rows, in book order.
    pub fn rows(&self) -> &[Row] {
        &self.rows
    }

    /// Show the columns of the ignored rows, or of the open ones. Returns whether they changed.
    pub fn show_ignored(&mut self, on: bool) -> bool {
        let cols = columns(on);
        let changed = cols != self.cols;
        self.cols = cols;
        changed
    }

    /// Replace the rows with `rows` (in book order). Returns what the table must do: the keys that
    /// appeared or went. A row equal to an old one keeps its identity: writing out every row to know it
    /// again is most of the time of a long list.
    pub fn set(&mut self, rows: Vec<Row>) -> Changed<CheckKey> {
        let mut seen: HashMap<u64, u32> = HashMap::new();
        let mut keys = Vec::with_capacity(rows.len());
        let mut places = HashMap::with_capacity(rows.len());
        // Both lists are in book order: the old row to look at next.
        let mut next = 0usize;
        self.identified = 0;
        // The old rows that keep their key, and the keys no old row was found for: only the others can have gone or
        // appeared.
        let mut stays = vec![false; self.keys.len()];
        let mut fresh = Vec::new();
        for (i, r) in rows.iter().enumerate() {
            let same = self.rows.iter().zip(&self.keys).enumerate().skip(next).take(LOOK_AHEAD).find(|(_, (old, _))| *old == r);
            let old = same.map(|(at, (_, key))| (at, *key));
            let id = match old {
                Some((at, key)) => {
                    next = at + 1;
                    key.0
                }
                None => {
                    self.identified += 1;
                    identity(r)
                }
            };
            let n = seen.entry(id).or_insert(0);
            let k = (id, *n);
            *n += 1;
            match old {
                Some((at, key)) if key == k => stays.get_mut(at).into_iter().for_each(|s| *s = true),
                _ => fresh.push(k),
            }
            keys.push(k);
            places.insert(k, i);
        }
        let went = self.keys.iter().zip(&stays).filter(|(k, stays)| !**stays && !places.contains_key(k)).map(|(k, _)| k);
        let mut touched: Vec<CheckKey> = went.chain(fresh.iter().filter(|k| !self.places.contains_key(k))).copied().collect();
        touched.sort_unstable();
        // A row whose place in the book order moved without changing (rare) is patched too.
        let moved = keys != self.keys && touched.is_empty();
        self.keys = keys;
        self.rows = rows;
        self.places = places;
        if moved {
            Changed::All
        } else if touched.is_empty() {
            Changed::Nothing
        } else {
            Changed::Keys(touched)
        }
    }
}

impl TableSource for ChecksSource {
    type Key = CheckKey;

    fn columns(&self) -> &[Column] {
        &self.cols
    }

    fn keys(&self) -> &[CheckKey] {
        &self.keys
    }

    fn contains(&self, key: CheckKey) -> bool {
        self.places.contains_key(&key)
    }

    fn cell(&self, key: CheckKey, col: ColumnId) -> Cell {
        let Some(r) = self.row(key) else { return Cell::Empty };
        let count = count_row(r.check.kind);
        match col {
            SEVERITY => match r.check.severity() {
                Severity::Error => Cell::Badge(tr!("checks.list.error").into(), Tone::Error),
                Severity::Warning => Cell::Badge(tr!("checks.list.warning").into(), Tone::Warning),
                Severity::Info => Cell::Badge(tr!("checks.list.info").into(), Tone::Neutral),
            },
            MESSAGE => Cell::Text(if count { crate::checks::which(&r.check) } else { crate::checks::what(&r.check) }),
            OBJECT if count => Cell::Empty,
            OBJECT => Cell::read(crate::checks::which(&r.check)),
            PAGE => Cell::Read { text: r.locator.clone(), go: r.check.page.is_some() },
            REASON => Cell::read(r.ignored.clone().unwrap_or_default()),
            IGNORE if !self.fixes => Cell::Empty,
            IGNORE if r.ignored.is_some() => Cell::Buttons(vec![crate::text::label(cp::PUT_BACK).to_string()]),
            IGNORE => Cell::Buttons(vec![crate::text::label(cp::IGNORE).to_string()]),
            FIX => match r.check.fix.filter(|_| self.fixes) {
                Some(f) => Cell::Buttons(fix_names(f)),
                None => Cell::Empty,
            },
            _ => Cell::Empty,
        }
    }

    fn row_label(&self, key: CheckKey, _: &ecad_widgets::table::Words) -> String {
        self.row(key).map(cp::row_label).unwrap_or_default()
    }

    fn chips(&self) -> &[&'static str] {
        // Names the table translates where it draws them.
        const CHIPS: &[&str] = &["Errors", "Warnings", "Notes", "Ignored"];
        CHIPS
    }

    fn chip(&self, key: CheckKey, chip: usize) -> bool {
        if chip == IGNORED_CHIP {
            return self.row(key).is_some_and(|r| r.ignored.is_some());
        }
        let want = [Severity::Error, Severity::Warning, Severity::Info].get(chip).copied();
        self.row(key).is_some_and(|r| Some(r.check.severity()) == want)
    }

    fn apart(&self) -> Option<usize> {
        Some(IGNORED_CHIP)
    }
}
