//! What a table shows: a [`TableSource`] gives the keys, the [`Column`]s and each
//! [`Cell`]; the table never holds its own copy of a value, it reads cells again for the keys the
//! source reports changed.

use std::borrow::Cow;
use std::fmt::Debug;
use std::hash::{Hash, Hasher};

use ecad_model::objects::report::NOT_APPLICABLE;
use ecad_model::palette::Color;

use crate::prim::Tone;

/// A column's identity within its source (stable across sorts and resizes).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ColumnId(pub u16);

/// How wide a column is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Width {
    /// Exactly this wide, not resizable.
    Fixed(f32),
    /// This wide at first; the user can resize it.
    Initial(f32),
    /// The room left.
    Remainder,
}

/// What a cell's editor holds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Editor {
    #[default]
    Text,
    Number,
    /// One of these words, picked from a [`crate::control::Select`]; an empty word is shown as
    /// "none". A pick commits at once; Up and Down step through the words, Enter commits, Esc reverts.
    Choice(&'static [&'static str]),
    /// One of what the source offers for that cell ([`TableSource::picks`]), from a searched list. A pick commits at
    /// once: an item's value, or [`TableSource::own_value`] of what was typed.
    Pick,
}

/// Whether a column's values are set here or read from the drawing ("What you set and
/// what is read").
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColumnKind {
    /// Set here: its [`Cell::Input`] cells look like fields and edit in place.
    Set(Editor),
    /// Read: plain grey text; a cell with a target goes to it.
    Read,
}

/// Where a column's text sits.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Align {
    #[default]
    Left,
    Right,
    Center,
}

/// What a column holds. The columns of every list start in this order, and those of one kind in the order their source gives
/// them; a list says what each of its columns holds and nothing of where it stands.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Holds {
    /// What names the row: its tag, its number, the item.
    Item,
    Description,
    Manufacturer,
    PartNo,
    /// The supplier, and its part number.
    Supplier,
    Location,
    Function,
    Quantity,
    /// The unit it is counted in, and how many are ordered.
    Unit,
    ToOrder,
    /// What is special to the list.
    #[default]
    Own,
    /// The row's checks.
    Checks,
    /// Where it is drawn, with its go-to.
    Page,
}

/// One column.
#[derive(Clone, Debug, PartialEq)]
pub struct Column {
    pub id: ColumnId,
    /// The title in English: the table shows it in the language shown each time it is drawn, so a table kept
    /// across a change of language follows it (the app gives it with `en!`). Owned for a title the project
    /// gives (a field's display name), shown as typed when no message carries it.
    pub title: Cow<'static, str>,
    pub width: Width,
    pub kind: ColumnKind,
    pub align: Align,
    /// A click on its header sorts by it.
    pub sortable: bool,
    /// It can be grouped by (the header's Group menu).
    pub groupable: bool,
    /// Its name in the column chooser when its title alone is not enough (two Cable columns:
    /// `From cable`, `To cable`); empty: its title.
    pub long: &'static str,
    /// The same value typed again and entered is a commit too: to type it says something the value does not.
    pub retyped: bool,
    /// It is hidden until the person ticks it in the column chooser, and in no CSV before.
    pub off: bool,
    /// It names the row, so it stays in view when the table is scrolled sideways; one that comes first is not moved either.
    /// When no column of the table says so, the first one with a title does.
    pub stays: bool,
    /// What it holds, which is where it stands until a person moves it.
    pub holds: Holds,
    /// Words of the app's own its cells show, in English: it starts wider by as much as they are longer in the language shown.
    pub words: &'static [&'static str],
}

impl Column {
    /// A read, sortable, left-aligned column.
    pub fn read(id: u16, title: impl Into<Cow<'static, str>>, width: Width) -> Self {
        Self {
            id: ColumnId(id),
            title: title.into(),
            width,
            kind: ColumnKind::Read,
            align: Align::Left,
            sortable: true,
            groupable: false,
            long: "",
            retyped: false,
            off: false,
            stays: false,
            holds: Holds::Own,
            words: &[],
        }
    }
    /// A set (editable) text column.
    pub fn set(id: u16, title: impl Into<Cow<'static, str>>, width: Width) -> Self {
        Self { kind: ColumnKind::Set(Editor::Text), ..Self::read(id, title, width) }
    }
    /// A set column whose value is one of `words`.
    pub fn choice(id: u16, title: impl Into<Cow<'static, str>>, width: Width, words: &'static [&'static str]) -> Self {
        Self { kind: ColumnKind::Set(Editor::Choice(words)), ..Self::read(id, title, width) }
    }
    /// A set column whose value is picked from a searched list, which can differ from cell to cell.
    pub fn pick(id: u16, title: impl Into<Cow<'static, str>>, width: Width) -> Self {
        Self { kind: ColumnKind::Set(Editor::Pick), ..Self::read(id, title, width) }
    }
    pub fn align(mut self, align: Align) -> Self {
        self.align = align;
        self
    }
    /// Its name in the column chooser (see [`Column::long`]).
    pub fn long(mut self, long: &'static str) -> Self {
        self.long = long;
        self
    }
    /// Hidden until it is ticked (see [`Column::off`]).
    pub fn off_until_ticked(mut self) -> Self {
        self.off = true;
        self
    }
    /// Stays in view when the table is scrolled sideways (see [`Column::stays`]).
    pub fn stays(mut self) -> Self {
        self.stays = true;
        self
    }
    /// What it holds (see [`Holds`]).
    pub fn holds(mut self, holds: Holds) -> Self {
        self.holds = holds;
        self
    }
    /// The words of the app's own its cells show (see [`Column::words`]).
    pub fn words(mut self, words: &'static [&'static str]) -> Self {
        self.words = words;
        self
    }
    /// Commit the same value typed again too (see [`Column::retyped`]).
    pub fn retyped(mut self) -> Self {
        self.retyped = true;
        self
    }
    pub fn groupable(mut self) -> Self {
        self.groupable = true;
        self
    }
    pub fn unsorted(mut self) -> Self {
        self.sortable = false;
        self
    }
    /// Whether its values are set here.
    pub fn is_set(&self) -> bool {
        matches!(self.kind, ColumnKind::Set(_))
    }
}

/// One mark in a [`LaneCell`]: a link lane passing a row.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Lane {
    /// The row is one the link joins (a dot).
    pub on: bool,
    /// The lane continues to the row above.
    pub up: bool,
    /// The lane continues to the row below.
    pub down: bool,
}

/// Link lanes beside a row (links between terminal blocks): lane `i` is drawn `i` steps right.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct LaneCell {
    pub lanes: Vec<Option<Lane>>,
    /// Shown next to the lanes (the bridge group, `● 1`).
    pub text: String,
}

/// The words a cell shows for a value that is not text (a toggle's on and off), in the language shown.
/// The table takes them from the context each frame ([`Words::shown`]); what the person sees is also what
/// the filter matches, the row's accessible name reads and the CSV writes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Words {
    pub yes: String,
    pub no: String,
}

impl Words {
    /// The words in the language `ctx` shows.
    pub fn shown(ctx: &egui::Context) -> Words {
        Words { yes: crate::i18n::t(ctx, "yes").to_string(), no: crate::i18n::t(ctx, "no").to_string() }
    }
}

impl Default for Words {
    /// The English words, before a frame has given the language shown.
    fn default() -> Self {
        Words { yes: "yes".into(), no: "no".into() }
    }
}

/// One cell's value and how it looks.
#[derive(Clone, Debug, PartialEq)]
pub enum Cell {
    /// Plain text (`text` colour).
    Text(String),
    /// A number with a unit, right-aligned; sorts by value.
    Number(f64, &'static str),
    /// A value in words around a number (`curve B, 16 A`): drawn like a number, sorts by `value` among them.
    Quantity { value: f64, text: String },
    /// A value set here: drawn as a field, edited in place (only in a [`ColumnKind::Set`] column).
    Input(String),
    /// A value read from the drawing: grey text; `go` makes it a go-to.
    Read { text: String, go: bool },
    /// A provisional value: the provisional colour with a dotted underline.
    Provisional(String),
    /// Colours, each ticked or not by a click, which reports [`crate::table::TableEvent::Button`] with its index. The ones
    /// not ticked are faint. Its text is the codes of those that are.
    Swatches(Vec<Swatch>),
    /// Colour swatches (a wire's colours).
    Swatch(Vec<Color>),
    /// On or off, drawn as [`crate::control::Toggle`]: a click reports
    /// [`crate::table::TableEvent::Button`] with index 0 (a core's Not used). It sorts by the value (off
    /// first) and reads as [`Words`]' yes or no.
    Toggle(bool),
    /// Ticked or not, drawn as a check box: a click reports [`crate::table::TableEvent::Button`] with
    /// index 0 (a channel's Not used). It sorts and reads like [`Cell::Toggle`].
    Check(bool),
    /// A colour code with its bar (a core's colour: a short bar, then `BN`); a
    /// code of two or three colours has as many bars.
    Colour(Vec<Color>, String),
    /// A small label in a tone.
    Badge(String, Tone),
    /// A label in a tone, with what resting the pointer on it says; a click goes from it: the worst check of a row, how many
    /// checks it has, and to them.
    Mark { text: String, tone: Tone, tip: String },
    /// Link lanes.
    Lanes(LaneCell),
    /// A row of a tree the source flattens into rows: indented by `depth` steps, a fold chevron when
    /// `open` is `Some` (a click on it reports [`crate::table::TableEvent::Button`] with index 0), then
    /// `text` in bold. Left on the cursor's row folds it and Right unfolds it, reported the same way;
    /// Right on an open row goes to the first row under it, Left on any other row to the row it is under.
    /// The table keeps no tree: the source leaves out the rows under a folded one. With `set`, in a
    /// [`ColumnKind::Set`] column, the text is drawn as a field and edited in place like [`Cell::Input`].
    Tree { depth: u16, open: Option<bool>, text: String, set: bool },
    /// A share against a limit: a thin bar filled to `value` (1 is full; above 1 it is capped with
    /// an over-end in the error tone), a tick at `mark`, the percent after it. Filled in the accent,
    /// in the warning tone above `mark`, in the error tone above 1. Sorts by `value`.
    Meter { value: f64, mark: f64 },
    /// Action buttons (a check's fixes): a click reports [`crate::table::TableEvent::Button`] with the
    /// button's index.
    Buttons(Vec<String>),
    /// A **?** button that opens Help: its name for a screen reader and its tip. A click reports
    /// [`crate::table::TableEvent::Button`].
    Help(String),
    /// A terminal of a strip, drawn: its body with its label, a ring each side (green and yellow bars
    /// for PE), the rail above the first and below the last of the strip.
    Terminal(TerminalCell),
    /// A small picture, whole and in its own shape. It has no text: another column names it.
    Picture(Picture),
    /// Its column does not apply to its row: `- - -`, quiet. It sorts, groups and is searched like a blank one.
    NotApplicable,
    /// Nothing yet: still to be filled, or nothing to say.
    Empty,
}

/// One colour of a [`Cell::Swatches`].
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Swatch {
    pub colours: Vec<Color>,
    /// Its name for a screen reader, and its tip.
    pub name: String,
    pub code: String,
    pub on: bool,
}

/// What a [`Cell::Picture`] draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Picture {
    pub texture: egui::TextureId,
    /// Its width and height in pixels.
    pub size: [usize; 2],
}

/// What a [`Cell::Terminal`] draws.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TerminalCell {
    /// Its label, in bold on the body (`2`, `1.L`).
    pub label: String,
    /// What typing in it starts from, where that is not the label it shows (`1` beside `1.L`).
    pub typed: Option<String>,
    /// Its level's number at the body's left (`1.2`) on a multi-level position.
    pub level: Option<String>,
    /// A protective earth terminal: the two colours of its bars (the drawing's earth colours).
    pub pe: Option<(Color, Color)>,
    /// The first and last of its strip: the rail shows above and below.
    pub first: bool,
    pub last: bool,
    /// A level of a multi-level position that is not its last: the body joins the one under it.
    pub joins_next: bool,
    /// Not drawn on any page yet (a spare or free one): drawn faint.
    pub faint: bool,
    /// Its label can be typed here (in a set column): it edits like an input cell.
    pub editable: bool,
}

/// What a group's row says, when its source says more than the group's value and count: its title
/// in bold, its words after it and a summary at the right.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GroupHead {
    pub title: String,
    pub words: String,
    pub right: String,
}

impl Cell {
    /// A read cell with no target.
    pub fn read(text: impl Into<String>) -> Self {
        Cell::Read { text: text.into(), go: false }
    }
    /// A read cell that goes to where the value is set.
    pub fn go(text: impl Into<String>) -> Self {
        Cell::Read { text: text.into(), go: true }
    }

    /// Its text as the person sees it, a toggle in `words`: what the CSV writes; [`Cell::value`] is
    /// what searches match, sorts compare (except numbers and toggles) and groups gather by.
    pub fn text<'a>(&'a self, words: &'a Words) -> Cow<'a, str> {
        match self {
            Cell::Text(t) | Cell::Input(t) | Cell::Provisional(t) | Cell::Badge(t, _) | Cell::Mark { text: t, .. } => Cow::Borrowed(t),
            Cell::Read { text, .. } | Cell::Quantity { text, .. } => Cow::Borrowed(text),
            Cell::Number(v, unit) => Cow::Owned(number_text(*v, unit)),
            Cell::Lanes(l) => Cow::Borrowed(&l.text),
            Cell::Tree { text, .. } => Cow::Borrowed(text),
            Cell::Meter { value, mark } => Cow::Owned(percent_text(*value, *mark)),
            Cell::Colour(_, t) => Cow::Borrowed(t),
            Cell::Toggle(on) | Cell::Check(on) => Cow::Borrowed(if *on { &words.yes } else { &words.no }),
            Cell::Terminal(t) => Cow::Borrowed(&t.label),
            Cell::NotApplicable => Cow::Borrowed(NOT_APPLICABLE),
            Cell::Swatches(all) => Cow::Owned(all.iter().filter(|s| s.on).map(|s| s.code.as_str()).collect::<Vec<_>>().join(", ")),
            Cell::Swatch(_) | Cell::Buttons(_) | Cell::Help(_) | Cell::Picture(_) | Cell::Empty => Cow::Borrowed(""),
        }
    }

    /// Its text as a value to search, sort and group by: none where its column does not apply.
    pub fn value<'a>(&'a self, words: &'a Words) -> Cow<'a, str> {
        if matches!(self, Cell::NotApplicable) { Cow::Borrowed("") } else { self.text(words) }
    }

    /// A fingerprint of what it shows, for the change tint: two cells that look the same have
    /// the same fingerprint. Not a copy of the value.
    pub fn fingerprint(&self) -> u64 {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        std::mem::discriminant(self).hash(&mut h);
        match self {
            Cell::Number(v, unit) => {
                v.to_bits().hash(&mut h);
                unit.hash(&mut h);
            }
            Cell::Read { text, go } => {
                text.hash(&mut h);
                go.hash(&mut h);
            }
            Cell::Swatch(c) => {
                for c in c {
                    (c.r, c.g, c.b, c.a).hash(&mut h);
                }
            }
            Cell::Colour(c, t) => {
                for c in c {
                    (c.r, c.g, c.b, c.a).hash(&mut h);
                }
                t.hash(&mut h);
            }
            Cell::Badge(t, tone) | Cell::Mark { text: t, tone, .. } => {
                t.hash(&mut h);
                tone.name().hash(&mut h);
            }
            Cell::Lanes(l) => l.hash(&mut h),
            Cell::Tree { depth, open, text, set } => (depth, open, text, set).hash(&mut h),
            Cell::Meter { value, mark } => (value.to_bits(), mark.to_bits()).hash(&mut h),
            Cell::Buttons(b) => b.hash(&mut h),
            Cell::Swatches(all) => all.iter().for_each(|s| (&s.code, s.on).hash(&mut h)),
            Cell::Toggle(on) | Cell::Check(on) => on.hash(&mut h),
            Cell::Picture(p) => (p.texture, p.size).hash(&mut h),
            Cell::Terminal(t) => (&t.label, &t.level, t.pe.is_some(), t.first, t.last, t.joins_next, t.faint).hash(&mut h),
            other => other.text(&Words::default()).hash(&mut h),
        }
        h.finish()
    }
}

/// `12.5 mm`, `3`: a number with no trailing zeros, and its unit.
pub(crate) fn number_text(v: f64, unit: &str) -> String {
    let n = if v.is_finite() && v.fract() == 0.0 && v.abs() < 1e15 {
        format!("{}", v as i64)
    } else {
        let s = format!("{v:.3}");
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    };
    if unit.is_empty() { n } else { format!("{n} {unit}") }
}

/// `31 %`: a share as a whole percent (`—` when it is not a number).
pub(crate) fn percent_text(v: f64, mark: f64) -> String {
    use ecad_model::geometry::units::{decimal_text, digits_apart};
    if !v.is_finite() {
        return "\u{2014}".to_string();
    }
    let p = v * 100.0;
    format!("{} %", decimal_text(p, digits_apart(p, &[mark * 100.0, 100.0], 0)))
}

/// What a source says changed since the table last read it (the update map's answer).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Changed<K> {
    /// Nothing the table shows.
    Nothing,
    /// These keys' rows: patch them (added, changed or removed).
    Keys(Vec<K>),
    /// Everything: rebuild (first show, reload, a feed that rolled over).
    All,
}

/// The rows a table shows. Implemented by each column set (`ecad-app`'s `lists`).
pub trait TableSource {
    /// The object's ID: the row ↔ object link.
    type Key: Copy + Ord + Hash + Debug;

    /// Its columns; they stand by what each [`Holds`].
    fn columns(&self) -> &[Column];

    /// Every row, in the source's own order (the order shown when no column sorts).
    fn keys(&self) -> &[Self::Key];

    /// Whether a row says the same as long as it keeps its key (another key stands for another row): its texts are then
    /// made only for the rows on screen, and for all of them while a search, a sort or a group reads them.
    fn rows_stay(&self) -> bool {
        false
    }

    /// Whether `key` is a row now. The default looks through [`TableSource::keys`].
    fn contains(&self, key: Self::Key) -> bool {
        self.keys().contains(&key)
    }

    /// Row `key`'s cell in column `col` ([`Cell::Empty`] for a key or column it does not know).
    fn cell(&self, key: Self::Key, col: ColumnId) -> Cell;

    /// What resting the pointer on a cell says, when its text does not say it all (why a value is a dash).
    fn tip(&self, _key: Self::Key, _col: ColumnId) -> Option<String> {
        None
    }

    /// The number and its unit (none is empty) a workbook has for this cell, where it is drawn as text; `None`: what is drawn.
    fn number(&self, _key: Self::Key, _col: ColumnId) -> Option<(f64, &'static str)> {
        None
    }

    /// What a copy of the row for a spreadsheet has in this cell, where its text does not say all that is drawn; `None`: its
    /// text.
    fn copied(&self, _key: Self::Key, _col: ColumnId) -> Option<String> {
        None
    }

    /// Whether this cell of an [`Editor::Pick`] column that shows a colour is picked here; false leaves it read.
    fn is_picked_here(&self, _key: Self::Key, _col: ColumnId) -> bool {
        true
    }

    /// Whether a marked cell ([`Cell::Provisional`] or [`Cell::Badge`]) of a set column is edited here, as its unmarked ones are.
    fn is_marked_set(&self, _key: Self::Key, _col: ColumnId) -> bool {
        false
    }

    /// Whether a [`Cell::Colour`] takes you to where its value is set, as a [`Cell::go`] does.
    fn leads(&self, _key: Self::Key, _col: ColumnId) -> bool {
        false
    }

    /// Whether what is typed in a cell of text column `col` is for every row picked: a click on one of them then edits it and
    /// they stay picked, as a click on a list does.
    fn is_for_all_picked(&self, _col: ColumnId) -> bool {
        false
    }

    /// What an [`Editor::Pick`] cell offers.
    fn picks(&self, _key: Self::Key, _col: ColumnId) -> crate::pick::PickList {
        crate::pick::PickList::default()
    }

    /// The value committed for one of the person's own typed in an [`Editor::Pick`] cell.
    fn own_value(&self, _col: ColumnId, typed: &str) -> String {
        typed.to_string()
    }

    /// The groups that group `group` of column `col` is in, from the top one down to itself: a tree's branches, listed in
    /// this order. One group: itself.
    fn group_levels(&self, _col: ColumnId, group: &str) -> Vec<String> {
        vec![group.to_string()]
    }

    /// The groups of column `col` that stand as headings while no row is in them, each as [`TableSource::group_levels`] names
    /// a group of one level. They are listed by that name, while nothing is searched for.
    fn empty_groups(&self, _col: ColumnId) -> Vec<String> {
        Vec::new()
    }

    /// The menu a right-click on the heading of group `group` opens; empty: none. A picked item is read with
    /// [`crate::table::Table::take_heading_menu`].
    fn heading_menu(&self, _group: &str) -> Vec<MenuItem> {
        Vec::new()
    }

    /// The menu a right-click on the title of column `col` opens; empty: the column chooser opens. A picked item is read with
    /// [`crate::table::Table::take_column_menu`].
    fn column_menu(&self, _col: ColumnId) -> Vec<MenuItem> {
        Vec::new()
    }

    /// What dropping row `key` on the heading of group `group` would do, as [`TableSource::drop_onto`] says it. `None`: what
    /// dropping it beside the rows does.
    fn drop_into(&self, _key: Self::Key, _group: &str) -> Option<Landing> {
        None
    }

    /// What the row of group `group` says (its title, words and summary), with `count` rows in it; `None`: its value and
    /// count.
    fn group_head(&self, _group: &str, _count: usize) -> Option<GroupHead> {
        None
    }

    /// The group the source itself puts row `key` in, while the table is neither grouped nor sorted by a column. Two or more
    /// rows of one such group are one row, closed until it is opened. They follow each other in [`TableSource::keys`].
    fn own_group(&self, _key: Self::Key) -> Option<&'static str> {
        None
    }

    /// The row's accessible label (tests and the control channel find it by this). The default is
    /// its cells' texts joined, as shown (`words`).
    fn row_label(&self, key: Self::Key, words: &Words) -> String {
        self.columns().iter().map(|c| self.cell(key, c.id).text(words).into_owned()).filter(|t| !t.is_empty()).collect::<Vec<_>>().join(", ")
    }

    /// The filter chips this source offers ("Provisional", "Not on a page yet").
    fn chips(&self) -> &[&'static str] {
        &[]
    }

    /// Whether row `key` passes chip `chip` (the person says whether two chips ask for all of them or any of them).
    fn chip(&self, _key: Self::Key, _chip: usize) -> bool {
        true
    }

    /// The chip whose rows stay out of the list, its other chips' counts and All until it is switched on; then only they
    /// show (`Ignored`).
    fn apart(&self) -> Option<usize> {
        None
    }

    /// How the search text matches row `key`, when the source has its own rule (`k1` finds
    /// `-K01`). `None`: the table's rule, any shown text containing the query.
    fn matches(&self, _key: Self::Key, _query: &str) -> Option<bool> {
        None
    }

    /// Whether the search looks in words of the source's own ([`TableSource::words`]), not in the shown texts. They are read
    /// only while there is a search.
    fn own_words(&self) -> bool {
        false
    }

    /// The words the search looks in for row `key`, in lower case, for a source with its own.
    fn words(&self, _key: Self::Key) -> String {
        String::new()
    }

    /// What row `key` is sorted by in column `col`, when that is not its shown text or number.
    fn rank(&self, _key: Self::Key, _col: ColumnId) -> Option<ecad_model::naming::order::Rank> {
        None
    }

    /// Whether a right-click on a row opens a menu ([`TableSource::row_menu`]).
    fn has_row_menu(&self) -> bool {
        false
    }

    /// Row `key`'s menu, in order; a picked item is read with [`crate::table::Table::take_menu`].
    fn row_menu(&self, _key: Self::Key) -> Vec<MenuItem> {
        Vec::new()
    }

    /// What dropping row `key` on row `onto` (`None`: on no row, above or below them) would do. Asked only while a row is
    /// dragged in a table with [`crate::table::Table::row_drop`].
    fn drop_onto(&self, _key: Self::Key, _onto: Option<Self::Key>) -> Landing {
        Landing::Nowhere(String::new())
    }
}

/// What dropping a row somewhere does, in words shown at the pointer (empty: nothing to say).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Landing {
    /// It lands, and this is what that does.
    There(String),
    /// It does nothing, and this is why.
    Nowhere(String),
}

/// An item of a row's menu: its words, and why it cannot be picked now (`None`: it can).
#[derive(Clone, Debug, PartialEq)]
pub struct MenuItem {
    pub label: String,
    pub greyed: Option<String>,
    /// The key that does the same on the picked row, as key caps show it.
    pub key: Option<String>,
}
