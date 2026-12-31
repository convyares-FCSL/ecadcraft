//! Checks as a column set: severity, message, object,
//! page (a go-to) and the fix buttons.
//!
//! **Update map.** The source is a copy of the rows of the project's kept Checks list. Only the rows that changed since the
//! last copy are taken in ([`ecad_electrical::checks::kept::Checks::follow`]), and the rows of a page that changed have
//! their place read again; every other commit: nothing. Full copy only on first show, a new project, a changed Show filter,
//! language or choice of checks, and a change of the pages. A row's words are made when it is drawn
//! ([`TableSource::rows_stay`]).

use ecad_text_macros::{en, tr};
use std::collections::{BTreeSet, HashMap};
use std::hash::{BuildHasherDefault, Hash, Hasher};

use ecad_widgets::prim::Tone;
use ecad_widgets::table::{Align, Cell, Changed, Column, ColumnId, GroupHead, TableSource, Width};
use {ecad_electrical::checks::Fix, ecad_electrical::checks::Kind, ecad_electrical::checks::Severity};

use crate::checks::panel::{self as cp, Row};
use ecad_electrical::checks::Check;
use ecad_model::PageId;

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
/// The **?** that opens Help at the row's check.
pub const HELP: ColumnId = ColumnId(7);
/// The chip that shows the ignored rows ([`TableSource::apart`]).
pub const IGNORED_CHIP: usize = 3;

/// The words of the severities, in English.
const SEVERITIES: &[&str] = &[en!("checks.list.error"), en!("checks.list.warning"), en!("checks.list.note")];

/// The columns: of the open rows, or of the ignored ones.
pub fn columns(ignored: bool) -> Vec<Column> {
    let last = if ignored {
        [Column::read(REASON.0, en!("checks.list.reason"), Width::Initial(260.0)), Column::read(IGNORE.0, "", Width::Initial(84.0))]
    } else {
        [Column::read(FIX.0, en!("checks.list.fix"), Width::Initial(250.0)).align(Align::Right), Column::read(IGNORE.0, "", Width::Initial(84.0))]
    };
    let mut cols = vec![
        Column::read(SEVERITY.0, en!("checks.list.severity"), Width::Initial(72.0)).words(SEVERITIES).stays().groupable(),
        Column::read(MESSAGE.0, en!("checks.list.message"), Width::Remainder).stays().groupable(),
        Column::read(OBJECT.0, en!("checks.list.object"), Width::Initial(110.0)).groupable(),
        Column::read(PAGE.0, en!("cables.detail.page"), Width::Initial(96.0)).groupable(),
    ];
    cols.extend(last);
    cols.push(Column::read(HELP.0, "", Width::Initial(36.0)));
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
    if let Fix::Plc(_, p) = f {
        return cp::plc_buttons(p).into_iter().map(str::to_string).collect();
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
            Fix::OpenStandards(ecad_model::StyleCatalogue::Wire) => tr!("checks.list.open_wire_types"),
            Fix::OpenStandards(_) => crate::text::label(cp::GO_TO_STANDARDS),
            Fix::OfferDrawn(_) => crate::text::label(cp::OFFER),
            Fix::RenumberStrip(_) => crate::text::label(cp::RENUMBER_STRIP),
            Fix::SetCores(_) => crate::text::label(cp::SET_CORES),
            Fix::NextFreeCore(_) => crate::text::label(cp::NEXT_FREE_CORE),
            Fix::JumperBarAcrossPartition(..) | Fix::JumperBarOrphan(..) => crate::text::label(cp::REMOVE),
            Fix::PlaceByRule(_) => crate::text::label(cp::PLACE_THEM),
            Fix::MoveTable(_) => crate::text::label(cp::MOVE_TABLE),
            Fix::MainSymbol(_) => crate::text::label(cp::MAKE_MAIN_SYMBOL),
            Fix::MarkBond(_) => tr!("checks.panel.this_is_the_bond"),
            Fix::RenumberPage(_) => crate::text::label(cp::RENUMBER_PAGE),
            Fix::Page(f) => f.label(),
            // Named by `PanelFix::labels` above.
            Fix::Panel(_) => "",
            Fix::MoveToNextFree(_) => crate::text::label(cp::MOVE_NEXT_FREE),
            Fix::MoveToNewPosition(_) => crate::text::label(cp::MOVE_NEW_POSITION),
            Fix::LevelMissing(..) => crate::text::label(cp::DROP_MISSING_LEVELS),
            Fix::FuseDevices => crate::text::label(cp::MAKE_STRIP_POSITION),
            // Named by `cp::plc_buttons` above.
            Fix::Plc(..) => "",
            Fix::ConnectorNextPin(_) => crate::text::label(cp::MOVE_NEXT_FREE),
            Fix::MarkPoles(_) => crate::text::label(cp::MARK_POLES),
            Fix::SetPins(..) => crate::text::label(cp::SET_PINS),
            Fix::PlaceMates(..) => crate::text::label(cp::PLACE_MATES),
            Fix::UseArticle(..) => crate::text::label(cp::USE_FOR_ALL),
            // Named above.
            Fix::PartTwice(..) => crate::text::label(cp::REMOVE_REPEAT),
            Fix::DropMissingFor(..) => crate::text::label(cp::REMOVE),
            Fix::ChoosePart(_) => tr!("checks.panel.type_part"),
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
            Fix::UpdateFrom3d(_) => tr!("cmd.panelfrom3d"),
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
    places: HashMap<CheckKey, usize, BuildHasherDefault<KeyHasher>>,
    /// How many of the rows are open: they come first, the ignored ones after them.
    open: usize,
    /// Which checks alone are listed, and the keys of their rows; `None` lists every row.
    only: Option<(Only, Vec<CheckKey>)>,
    /// Row identities worked out by the last copy (tests: only the rows that changed).
    pub identified: usize,
    /// Fix buttons are offered (the project can be written).
    pub fixes: bool,
}

impl Default for ChecksSource {
    fn default() -> Self {
        Self { cols: columns(false), rows: Vec::new(), keys: Vec::new(), places: HashMap::default(), open: 0, only: None, identified: 0, fixes: true }
    }
}

/// Passes a [`CheckKey`] on: it is a hash already.
#[derive(Debug, Default)]
struct KeyHasher(u64);

impl Hasher for KeyHasher {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, bytes: &[u8]) {
        for b in bytes {
            self.0 = self.0.rotate_left(8) ^ u64::from(*b);
        }
    }
    fn write_u64(&mut self, n: u64) {
        self.0 ^= n;
    }
    fn write_u32(&mut self, n: u32) {
        self.0 = self.0.wrapping_add(u64::from(n).wrapping_mul(0x9e37_79b9_7f4a_7c15));
    }
}

fn identity(r: &Row) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    format!("{:?}|{:?}|{:?}|{:?}|{}|{:?}", r.check.kind, r.check.page, r.check.at, r.check.object, r.check.which(), r.check.fix).hash(&mut h);
    r.locator.hash(&mut h);
    r.ignored.hash(&mut h);
    h.finish()
}

/// Which checks alone are listed.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Only {
    Page(PageId),
    /// These rows: those about what a list's row is.
    Rows(BTreeSet<CheckKey>),
}

impl Only {
    fn has(&self, r: &Row, key: CheckKey) -> bool {
        match self {
            Only::Page(p) => r.check.page == Some(*p),
            Only::Rows(keys) => keys.contains(&key),
        }
    }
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

    /// List only the checks that `only` says, or every check. The table then takes the rows whole.
    pub(crate) fn list_only(&mut self, only: Option<Only>) {
        self.only = only.map(|o| (o, Vec::new()));
        self.list();
    }

    /// Which checks alone are listed.
    pub(crate) fn only(&self) -> Option<&Only> {
        self.only.as_ref().map(|(o, _)| o)
    }

    /// Read the listed rows again from the rows.
    fn list(&mut self) {
        if let Some((only, keys)) = &mut self.only {
            *keys = self.rows.iter().zip(&self.keys).filter(|(r, k)| only.has(r, **k)).map(|(_, k)| *k).collect();
        }
    }

    /// The keys of every row, in book order, whichever are listed.
    pub(crate) fn all_keys(&self) -> &[CheckKey] {
        &self.keys
    }

    /// The open rows, in book order.
    pub fn open_rows(&self) -> &[Row] {
        self.rows.get(..self.open).unwrap_or_default()
    }

    /// Replace the rows with `rows` (the open ones, then the ignored ones, each in book order).
    pub fn set(&mut self, rows: Vec<Row>) {
        self.identified = rows.len();
        self.open = rows.iter().take_while(|r| r.ignored.is_none()).count();
        self.keys = Vec::with_capacity(rows.len());
        self.places.clear();
        for (i, r) in rows.iter().enumerate() {
            let k = self.free_key(identity(r));
            self.keys.push(k);
            self.places.insert(k, i);
        }
        self.rows = rows;
        self.list();
    }

    /// The key of a new row of identity `id`: the first of those that say the same not taken.
    fn free_key(&self, id: u64) -> CheckKey {
        let mut n = 0;
        while self.places.contains_key(&(id, n)) {
            n += 1;
        }
        (id, n)
    }

    /// Take in what changed: the rows `went`, the rows `came`, and the places on `pages` read again by `locator`; `order`
    /// is each page's place in the book. Returns what the table must do; `None` when a row that went is not here (the
    /// copy is not of this list: take it whole).
    pub fn patch(
        &mut self, order: &HashMap<PageId, usize>, went: &[Row], came: Vec<Row>, pages: &BTreeSet<PageId>, mut locator: impl FnMut(&Check) -> String,
    ) -> Option<Changed<CheckKey>> {
        self.identified = 0;
        let key = |r: &Row| (r.ignored.is_some(), r.check.order_key(order));
        let mut came = came;
        let mut gone = BTreeSet::new();
        for r in went {
            // A row its subject still has stays.
            if let Some(i) = came.iter().position(|c| c.check == r.check && c.ignored == r.ignored) {
                came.swap_remove(i);
                continue;
            }
            let from = self.rows.partition_point(|x| key(x) < key(r));
            let same = |x: &Row| x.check == r.check && x.ignored == r.ignored;
            let near = self.rows.iter().enumerate().skip(from).take_while(|(_, x)| key(x) == key(r));
            gone.insert(near.filter(|(i, x)| !gone.contains(i) && same(x)).map(|(i, _)| i).next()?);
        }
        if !pages.is_empty() {
            for (i, r) in self.rows.iter().enumerate().filter(|(_, r)| r.check.page.is_some_and(|p| pages.contains(&p))) {
                if gone.contains(&i) {
                    continue;
                }
                let at = locator(&r.check);
                if at != r.locator {
                    came.push(Row { locator: at, ..r.clone() });
                    gone.insert(i);
                }
            }
        }
        if gone.is_empty() && came.is_empty() {
            return Some(Changed::Nothing);
        }
        let mut touched = Vec::with_capacity(gone.len() + came.len());
        let mut from = usize::MAX;
        for i in gone.into_iter().rev() {
            let (r, k) = (self.rows.remove(i), self.keys.remove(i));
            self.open -= usize::from(r.ignored.is_none());
            self.places.remove(&k);
            touched.push(k);
            from = from.min(i);
        }
        for r in came {
            self.identified += 1;
            let k = self.free_key(identity(&r));
            let i = self.rows.partition_point(|x| key(x) <= key(&r));
            self.open += usize::from(r.ignored.is_none());
            self.rows.insert(i, r);
            self.keys.insert(i, k);
            self.places.insert(k, i);
            touched.push(k);
            from = from.min(i);
        }
        for (i, k) in self.keys.iter().enumerate().skip(from) {
            self.places.insert(*k, i);
        }
        touched.sort_unstable();
        touched.dedup();
        self.list();
        Some(Changed::Keys(touched))
    }
}

impl TableSource for ChecksSource {
    type Key = CheckKey;

    fn columns(&self) -> &[Column] {
        &self.cols
    }

    fn keys(&self) -> &[CheckKey] {
        self.only.as_ref().map_or(&self.keys, |(_, keys)| keys)
    }

    fn rows_stay(&self) -> bool {
        true
    }

    fn contains(&self, key: CheckKey) -> bool {
        match &self.only {
            None => self.places.contains_key(&key),
            Some((only, _)) => self.row(key).is_some_and(|r| only.has(r, key)),
        }
    }

    fn cell(&self, key: CheckKey, col: ColumnId) -> Cell {
        let Some(r) = self.row(key) else { return Cell::Empty };
        let count = count_row(r.check.kind);
        match col {
            SEVERITY => match r.check.severity() {
                Severity::Error => Cell::Badge(tr!("checks.list.error").into(), Tone::Error),
                Severity::Warning => Cell::Badge(tr!("checks.list.warning").into(), Tone::Warning),
                Severity::Note => Cell::Badge(tr!("checks.list.note").into(), Tone::Neutral),
            },
            MESSAGE => Cell::Text(if count { crate::checks::which(&r.check) } else { crate::checks::what(&r.check) }),
            OBJECT if count => Cell::Empty,
            OBJECT => Cell::read(crate::checks::which(&r.check)),
            PAGE => Cell::Read { text: r.locator.clone(), go: r.check.page.is_some() },
            REASON => Cell::read(r.ignored.clone().unwrap_or_default()),
            IGNORE if !self.fixes => Cell::Empty,
            IGNORE if r.ignored.is_some() => Cell::Buttons(vec![crate::text::label(cp::PUT_BACK).to_string()]),
            IGNORE => Cell::Buttons(vec![crate::text::label(cp::IGNORE).to_string()]),
            HELP => Cell::Help(tr!("checks.list.help_on_this_check").into()),
            FIX => match r.check.fix.filter(|_| self.fixes) {
                Some(f) => Cell::Buttons(fix_names(f)),
                None => Cell::Empty,
            },
            _ => Cell::Empty,
        }
    }

    /// The notes of one kind are one row that opens; an ignored one stands by itself, with its reason.
    fn own_group(&self, key: CheckKey) -> Option<&'static str> {
        let r = self.row(key).filter(|r| r.ignored.is_none())?;
        (r.check.severity() == Severity::Note).then(|| r.check.kind.name())
    }

    fn group_head(&self, group: &str, count: usize) -> Option<GroupHead> {
        let kind = Kind::ALL.into_iter().find(|k| k.name() == group)?;
        let words = crate::inspector::check_card::severity_count(Severity::Note, count);
        Some(GroupHead { title: crate::checks::kind_words(kind), words, right: String::new() })
    }

    fn has_row_menu(&self) -> bool {
        true
    }

    fn row_menu(&self, _: CheckKey) -> Vec<ecad_widgets::table::MenuItem> {
        vec![ecad_widgets::table::MenuItem { label: tr!("checks.list.help_on_this_check").into(), greyed: None, key: None }]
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
        let want = [Severity::Error, Severity::Warning, Severity::Note].get(chip).copied();
        self.row(key).is_some_and(|r| Some(r.check.severity()) == want)
    }

    fn apart(&self) -> Option<usize> {
        Some(IGNORED_CHIP)
    }
}
