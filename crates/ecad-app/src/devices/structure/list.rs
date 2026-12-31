//! One list of Devices ▸ Structure as a table source: the project's locations or functions, each entry followed by those
//! under it. A folded entry's rows are left out and its counts then take in what is under it. A list with no entry under
//! another is a plain list. Nothing here changes the project.

use crate::checks::column::Checked as _;
use ecad_electrical::checks::About;
use std::collections::{BTreeSet, HashMap};

use ecad_electrical::locations::commands::designations::DesignationRow;
use ecad_electrical::locations::designations::{Aspect, Entry};
use ecad_model::objects::fields::Object;
use ecad_model::{UserFieldNo, Word as _};
use ecad_text_macros::{en, tr};
use ecad_widgets::table::{Cell, Column, ColumnId, Holds, Landing, MenuItem, TableSource, Width, Words};

use crate::commands::ribbon::StructureRun;
use crate::reports::report::DASH;
use crate::shell::ribbon::Greyed;

pub(super) const TAG: ColumnId = ColumnId(0);
pub(super) const DESCRIPTION: ColumnId = ColumnId(1);
const DEVICES: ColumnId = ColumnId(2);
const PAGES: ColumnId = ColumnId(3);
const ENCLOSURE: ColumnId = ColumnId(4);
const USED: ColumnId = ColumnId(5);

/// A location's enclosure: its size in words and its layout page.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Housing {
    pub(super) size: String,
    pub(super) page: Option<(ecad_model::PageId, String)>,
}

/// An entry's id: what a row is known by, so it stays the same row when it is renamed or moved.
pub(super) type EntryId = u128;

/// The row menu's items, in order: what the ribbon and the keys run on the picked entry.
pub(super) const MENU: [StructureRun; 9] = [
    StructureRun::AddUnder,
    StructureRun::AddBeside,
    StructureRun::MoveUp,
    StructureRun::MoveUnder,
    StructureRun::MoveTo,
    StructureRun::Merge,
    StructureRun::MakeDefault,
    StructureRun::ShowDevices,
    StructureRun::Remove,
];

/// The keys of the picked entry while its list has the keyboard: the binding, and what it runs.
pub(super) const KEYS: [(&str, StructureRun); 4] = [
    ("structure.add_under", StructureRun::AddUnder),
    ("structure.add_beside", StructureRun::AddBeside),
    ("structure.move_up", StructureRun::MoveUp),
    ("structure.move_under", StructureRun::MoveUnder),
];

#[derive(Debug)]
pub(super) struct List {
    cols: Vec<Column>,
    pub(super) rows: Vec<DesignationRow>,
    /// Each row's id, and where its branch ends: the first row after it that is not under it.
    ids: Vec<EntryId>,
    ends: Vec<usize>,
    at: HashMap<EntryId, usize>,
    /// The rows shown: none under a folded entry, all of them while something is searched for.
    keys: Vec<EntryId>,
    folded: BTreeSet<EntryId>,
    searching: bool,
    /// Whether an entry stands under another.
    nested: bool,
    pub(super) housing: HashMap<EntryId, Housing>,
    pub(super) writable: bool,
    aspect: Aspect,
    /// The names of a location's user fields, which head their columns.
    names: crate::reports::report::Names,
    /// What one with a list offers.
    pub(super) lists: crate::reports::report::Lists,
    checks: crate::checks::column::RowChecks,
}

/// What row `r` says in user field `n`.
pub(super) fn user_text(r: &DesignationRow, n: UserFieldNo) -> String {
    let number = n.index() + 1;
    r.user_fields.iter().find(|f| usize::from(f.number) == number).and_then(|f| f.value.clone()).unwrap_or_default()
}

impl crate::checks::column::Checked for List {
    crate::checks::column::kept!();
    fn about(&self, key: EntryId) -> Vec<About> {
        vec![match self.aspect {
            Aspect::Location => About::Location(ecad_model::LocationId(key)),
            Aspect::Function => About::Function(ecad_model::FunctionId(key)),
        }]
    }
}

impl List {
    pub(super) fn of(aspect: Aspect) -> List {
        List {
            cols: Vec::new(),
            rows: Vec::new(),
            ids: Vec::new(),
            ends: Vec::new(),
            at: HashMap::new(),
            keys: Vec::new(),
            folded: BTreeSet::new(),
            searching: false,
            nested: false,
            housing: HashMap::new(),
            writable: false,
            aspect,
            names: Default::default(),
            lists: Default::default(),
            checks: Default::default(),
        }
    }

    /// Take `rows` and `housing` as the project has them now.
    pub(super) fn fill(&mut self, rows: &[DesignationRow], housing: HashMap<EntryId, Housing>) {
        self.rows = rows.to_vec();
        self.housing = housing;
        // Every row has each field with a name.
        let of = |f: &ecad_electrical::user_fields::UserField| {
            let n = UserFieldNo::ALL.get(usize::from(f.number).checked_sub(1)?)?;
            Some((n.field(Object::Designation)?, f.name.clone()?))
        };
        self.names = rows.first().into_iter().flat_map(|r| &r.user_fields).filter_map(of).collect();
        self.ids = rows.iter().map(|r| ecad_model::hex_id(&r.key).unwrap_or_default()).collect();
        self.at = self.ids.iter().enumerate().map(|(i, id)| (*id, i)).collect();
        self.nested = rows.iter().any(|r| r.depth > 0);
        self.ends = vec![rows.len(); rows.len()];
        let mut open: Vec<usize> = Vec::new();
        for (i, r) in rows.iter().enumerate() {
            while let Some(top) = open.pop_if(|o| rows.get(*o).is_some_and(|x| x.depth >= r.depth)) {
                if let Some(e) = self.ends.get_mut(top) {
                    *e = i;
                }
            }
            open.push(i);
        }
        let at = &self.at;
        self.folded.retain(|id| at.contains_key(id));
        self.lay_out();
    }

    /// The columns and the rows shown, from the rows, the folds and whether something is searched for.
    fn lay_out(&mut self) {
        self.checks.copied();
        self.keys.clear();
        let mut i = 0;
        while let Some(id) = self.ids.get(i).copied() {
            self.keys.push(id);
            i = if self.closed(i) { self.ends.get(i).copied().unwrap_or(i + 1) } else { i + 1 };
        }
        let set = |id: ColumnId, title: &'static str, w: f32| Column::set(id.0, title, Width::Initial(w));
        let read = |id: ColumnId, title: &'static str, w: Width| Column::read(id.0, title, w);
        self.cols = vec![
            set(TAG, en!("settings.designations.tag"), 160.0).holds(Holds::Item),
            set(DESCRIPTION, en!("cables.editor.description"), 130.0).holds(Holds::Description),
            read(DEVICES, en!("devices.panel.devices"), Width::Initial(70.0)),
            read(PAGES, en!("developer.debugger.pages"), Width::Initial(60.0)),
        ];
        // Its column is there once a location has an enclosure.
        if !self.housing.is_empty() {
            self.cols.push(read(ENCLOSURE, en!("inspector.panel_page.enclosure"), Width::Initial(130.0)));
        }
        if self.aspect == Aspect::Location {
            self.cols.extend(crate::reports::report::user_columns(Object::Designation, &self.names, Some(&self.lists)));
        }
        self.cols.push(read(USED, en!("settings.style_catalogues.used_by"), Width::Remainder));
        self.cols.push(crate::checks::column::column());
        // A tree keeps its own order.
        if self.nested {
            self.cols.iter_mut().for_each(|c| c.sortable = false);
        }
    }

    pub(super) fn nested(&self) -> bool {
        self.nested
    }

    pub(super) fn index(&self, id: EntryId) -> Option<usize> {
        self.at.get(&id).copied()
    }

    pub(super) fn row(&self, id: EntryId) -> Option<&DesignationRow> {
        self.rows.get(self.index(id)?)
    }

    pub(super) fn id(&self, i: usize) -> Option<EntryId> {
        self.ids.get(i).copied()
    }

    /// Row `i` and every row under it.
    pub(super) fn branch(&self, i: usize) -> &[DesignationRow] {
        self.ends.get(i).and_then(|end| self.rows.get(i..*end)).unwrap_or_default()
    }

    /// Whether entry `id` is `top` or stands under it.
    fn inside(&self, id: EntryId, top: EntryId) -> bool {
        self.index(top).zip(self.index(id)).is_some_and(|(t, i)| i >= t && self.ends.get(t).is_some_and(|e| i < *e))
    }

    /// Whether row `i` is folded with rows under it left out.
    fn closed(&self, i: usize) -> bool {
        !self.searching && self.branch(i).len() > 1 && self.ids.get(i).is_some_and(|id| self.folded.contains(id))
    }

    /// Fold entry `id`, or unfold it. The entry the picked one `picked` is now left out under, if it is.
    pub(super) fn fold(&mut self, id: EntryId, picked: Option<EntryId>) -> Option<EntryId> {
        if !self.folded.remove(&id) {
            self.folded.insert(id);
        }
        self.lay_out();
        picked.filter(|p| *p != id && self.folded.contains(&id) && self.inside(*p, id)).map(|_| id)
    }

    /// Unfold everything entry `id` stands under, and itself with `also`. Whether the rows shown changed.
    pub(super) fn open_to(&mut self, id: EntryId, also: bool) -> bool {
        let before = self.folded.len();
        if also {
            self.folded.remove(&id);
        }
        let mut at = self.row(id).and_then(|r| r.parent.as_deref()).and_then(ecad_model::hex_id);
        while let Some(x) = at {
            self.folded.remove(&x);
            at = self.row(x).and_then(|r| r.parent.as_deref()).and_then(ecad_model::hex_id);
        }
        let changed = self.folded.len() != before;
        if changed {
            self.lay_out();
        }
        changed
    }

    /// While something is searched for every row is a candidate, folded or not. Whether that changed.
    pub(super) fn search(&mut self, searching: bool) -> bool {
        let changed = self.searching != searching;
        if changed {
            self.searching = searching;
            self.lay_out();
        }
        changed
    }

    /// The entry beside `id` that stands just above it: the one before it under the same parent.
    fn above(&self, id: EntryId) -> Option<EntryId> {
        let i = self.index(id)?;
        let depth = self.rows.get(i)?.depth;
        let before = self.rows.get(..i)?.iter().rposition(|r| r.depth <= depth)?;
        self.rows.get(before).filter(|r| r.depth == depth)?;
        self.id(before)
    }

    /// What putting entry `id` under `parent` (`None`: at the top level) does, in words, or why it cannot be done.
    pub(super) fn move_said(&self, id: EntryId, parent: Option<EntryId>) -> Result<String, Greyed> {
        let Some(r) = self.row(id) else { return Err(Greyed(String::new())) };
        let to = parent.and_then(|p| self.row(p));
        if parent == Some(id) {
            return Err(Greyed(String::new()));
        }
        if parent.is_some_and(|p| self.inside(p, id)) {
            return Err(Greyed(tr!("devices.structure.inside_itself").into()));
        }
        if r.parent.as_deref() == to.map(|t| t.key.as_str()) {
            return Err(Greyed(match to {
                Some(t) => tr!("devices.structure.already_under", name = t.designation.clone()),
                None => tr!("devices.structure.already_at_the_top").into(),
            }));
        }
        // What stands under `parent` already: the rows one level down in its branch.
        let (rows, depth) = match parent.and_then(|p| self.index(p)) {
            Some(i) => (self.branch(i), to.map_or(0, |t| t.depth + 1)),
            None => (self.rows.as_slice(), 0),
        };
        if rows.iter().any(|x| x.depth == depth && x.tag.eq_ignore_ascii_case(&r.tag)) {
            return Err(Greyed(match to {
                Some(t) => tr!("devices.structure.has_tag_already", name = t.designation.clone(), tag = r.tag.clone()),
                None => tr!("devices.structure.top_has_tag_already", tag = r.tag.clone()),
            }));
        }
        Ok(match to {
            Some(t) => tr!("devices.structure.under_name", name = t.designation.clone()),
            None => tr!("devices.structure.to_the_top_level").into(),
        })
    }

    /// Where one level up puts entry `id`, or why it cannot go there.
    pub(super) fn up(&self, id: EntryId) -> Result<Option<EntryId>, Greyed> {
        let parent = self.row(id).and_then(|r| r.parent.as_deref()).and_then(ecad_model::hex_id);
        let to = parent.and_then(|p| self.row(p)).and_then(|p| p.parent.as_deref()).and_then(ecad_model::hex_id);
        self.move_said(id, to).map(|_| to)
    }

    /// The entry just above `id` beside it, to go under, or why it cannot.
    pub(super) fn under(&self, id: EntryId) -> Result<Option<EntryId>, Greyed> {
        let Some(to) = self.above(id) else { return Err(Greyed(tr!("devices.structure.nothing_beside_above").into())) };
        self.move_said(id, Some(to)).map(|_| Some(to))
    }

    /// `2`, or for a folded row what is at it and what is under it: `2 + 12`.
    fn count(&self, i: usize, here: usize, all: usize) -> Cell {
        if self.closed(i) && all > here {
            Cell::Quantity { value: all as f64, text: format!("{here} + {}", all - here) }
        } else {
            Cell::Number(here as f64, "")
        }
    }

    /// What uses row `i`, in words; for a folded row what uses it and all under it.
    fn used(&self, i: usize) -> String {
        let Some(r) = self.rows.get(i) else { return String::new() };
        let branch = self.branch(i);
        if self.closed(i) && branch.iter().skip(1).any(|x| !x.unused) {
            tr!("devices.structure.here_and_under", uses = crate::text::said(&DesignationRow::said_of_branch(branch)))
        } else {
            crate::text::said(&r.said())
        }
    }

    /// The menu's words for `run` on entry `id`.
    fn words(&self, run: StructureRun, id: EntryId) -> String {
        match run {
            StructureRun::AddUnder => tr!("devices.structure.add_under_this"),
            StructureRun::AddBeside => tr!("devices.structure.add_beside_this"),
            StructureRun::MoveUp => tr!("devices.structure.move_up_a_level"),
            StructureRun::MoveUnder => match self.above(id).and_then(|x| self.row(x)) {
                Some(to) => return tr!("devices.structure.move_under_name", name = to.designation.clone()),
                None => tr!("devices.structure.move_under_the_one_above"),
            },
            StructureRun::MoveTo => tr!("devices.structure.move_to"),
            StructureRun::Merge => tr!("settings.designations.merge_into"),
            StructureRun::MakeDefault => tr!("settings.designations.make_default"),
            StructureRun::ShowDevices => tr!("settings.designations.show_devices"),
            StructureRun::Remove => tr!("cables.editor.remove"),
            StructureRun::AddLocation | StructureRun::AddFunction | StructureRun::RemoveUnused => "",
        }
        .to_string()
    }

    /// Why `run` cannot run on entry `id` now (`None`: it can).
    pub(super) fn greyed(&self, run: StructureRun, id: EntryId) -> Option<String> {
        let i = self.index(id)?;
        let r = self.rows.get(i)?;
        if !self.writable && run != StructureRun::ShowDevices {
            return Some(crate::text::label(crate::commands::actions::READ_ONLY).to_string());
        }
        let when = |greyed: bool, why: &str| greyed.then(|| why.to_string());
        match run {
            StructureRun::MoveUp => self.up(id).err().map(|why| why.0),
            StructureRun::MoveUnder => self.under(id).err().map(|why| why.0),
            // At the top with nothing else in the list there is nowhere to go.
            StructureRun::MoveTo => when(r.depth == 0 && self.branch(i).len() == self.rows.len(), tr!("devices.structure.nowhere_else")),
            StructureRun::Merge => when(self.branch(i).len() == self.rows.len(), tr!("devices.structure.there_is_no_other_entry_to")),
            StructureRun::MakeDefault => when(r.default, tr!("devices.structure.already_the_default")),
            StructureRun::ShowDevices => when(r.devices == 0, tr!("devices.structure.no_device_has_it")),
            StructureRun::Remove => self.kept_by(i),
            StructureRun::AddUnder | StructureRun::AddBeside | StructureRun::AddLocation | StructureRun::AddFunction | StructureRun::RemoveUnused => {
                None
            }
        }
    }

    /// The entries `id` can go under or be merged into, in tree order: all but itself and what is under it.
    pub(super) fn others(&self, a: Aspect, id: EntryId) -> Vec<Entry> {
        let Some(i) = self.index(id) else { return Vec::new() };
        let end = self.ends.get(i).copied().unwrap_or(i + 1);
        let entry = |r: &DesignationRow| Entry {
            aspect: a,
            key: r.key.clone(),
            parent: r.parent.clone(),
            tag: r.tag.clone(),
            designation: r.designation.clone(),
            depth: r.depth,
            description: r.description.clone(),
            descriptions: r.descriptions.iter().filter_map(|(l, d)| Some((*l, d.parse().ok()?))).collect(),
        };
        self.rows.iter().enumerate().filter(|(n, _)| *n < i || *n >= end).map(|(_, r)| entry(r)).collect()
    }

    /// Why entry `r` at row `i` cannot be removed: what still uses it, or something under it.
    fn kept_by(&self, i: usize) -> Option<String> {
        let r = self.rows.get(i).filter(|r| !r.unused)?;
        let branch = self.branch(i);
        let said = DesignationRow::said_of_branch(branch);
        let uses = if branch.iter().any(|x| x.under > 0 || x.pages_under > 0 || x.default) && branch.len() > 1 {
            tr!("devices.structure.here_and_under", uses = crate::text::said(&said))
        } else {
            crate::text::said(&r.said())
        };
        Some(format!("{} {uses}", tr!("devices.structure.still_used_by")))
    }
}

impl TableSource for List {
    type Key = EntryId;
    fn columns(&self) -> &[Column] {
        &self.cols
    }
    fn picks(&self, _: EntryId, col: ColumnId) -> ecad_widgets::pick::PickList {
        crate::reports::report::user_picks(&self.lists, Object::Designation, col)
    }
    fn keys(&self) -> &[EntryId] {
        &self.keys
    }
    fn cell(&self, k: EntryId, col: ColumnId) -> Cell {
        let Some((i, r)) = self.index(k).and_then(|i| Some((i, self.rows.get(i)?))) else { return Cell::Empty };
        let dash = || Cell::Read { text: DASH.into(), go: false };
        let typed = |text: String| if self.writable { Cell::Input(text) } else { Cell::Read { text, go: false } };
        match col {
            TAG if self.nested => Cell::Tree {
                depth: u16::try_from(r.depth).unwrap_or(u16::MAX),
                open: (!self.searching && self.branch(i).len() > 1).then(|| !self.closed(i)),
                text: r.tag.clone(),
                set: self.writable,
            },
            TAG => typed(r.tag.clone()),
            crate::checks::column::CHECKS => self.checks_cell(k),
            DESCRIPTION => typed(r.description.clone().unwrap_or_default()),
            DEVICES => self.count(i, r.devices, r.under),
            PAGES => self.count(i, r.pages, r.pages_under),
            ENCLOSURE => self.housing.get(&k).map_or_else(dash, |h| Cell::Read { text: h.size.clone(), go: h.page.is_some() }),
            USED if r.default => Cell::Badge(tr!("devices.structure.default").into(), ecad_widgets::prim::Tone::Neutral),
            USED if r.unused => Cell::Badge(tr!("cables.list.not_used").into(), ecad_widgets::prim::Tone::Warning),
            USED => Cell::Read { text: self.used(i), go: false },
            _ => crate::reports::report::user_cell(col, self.writable, |n| user_text(r, n)).unwrap_or(Cell::Empty),
        }
    }
    /// Its full designation, then what the row shows.
    fn row_label(&self, k: EntryId, words: &Words) -> String {
        let shown = self.cols.iter().filter(|c| c.id != TAG).map(|c| self.cell(k, c.id).text(words).into_owned());
        let name = self.row(k).map(|r| r.designation.clone()).unwrap_or_default();
        std::iter::once(name).chain(shown).filter(|t| !t.is_empty()).collect::<Vec<_>>().join(", ")
    }
    fn tip(&self, k: EntryId, col: ColumnId) -> Option<String> {
        let i = self.index(k)?;
        let r = self.rows.get(i)?;
        let split = |here: usize, all: usize| {
            (self.closed(i) && all > here).then(|| tr!("devices.structure.n_here_n_under", here = here as u64, under = (all - here) as u64))
        };
        match col {
            TAG => (r.depth > 0).then(|| r.designation.clone()),
            DEVICES => split(r.devices, r.under),
            PAGES => split(r.pages, r.pages_under),
            ENCLOSURE => {
                let page = self.housing.get(&k)?.page.as_ref()?;
                Some(format!("{} {}", tr!("devices.structure.layout_page"), page.1))
            }
            USED if !r.unused => Some(self.used(i)),
            _ => None,
        }
    }
    /// An entry matches by its full designation, its description or its user fields, and stays for one under it that does.
    fn matches(&self, k: EntryId, query: &str) -> Option<bool> {
        let holds = |r: &DesignationRow| {
            r.designation.to_lowercase().contains(query)
                || r.description.as_ref().is_some_and(|d| d.to_lowercase().contains(query))
                || r.user_fields.iter().filter(|f| f.name.is_some()).filter_map(|f| f.value.as_ref()).any(|v| v.to_lowercase().contains(query))
        };
        self.index(k).map(|i| self.branch(i).iter().any(holds))
    }
    fn drop_onto(&self, k: EntryId, onto: Option<EntryId>) -> Landing {
        self.move_said(k, onto).map_or_else(|why| Landing::Nowhere(why.0), Landing::There)
    }
    fn has_row_menu(&self) -> bool {
        true
    }
    fn row_menu(&self, k: EntryId) -> Vec<MenuItem> {
        MENU.into_iter()
            .map(|run| {
                let key = KEYS.iter().find(|(_, r)| *r == run).map(|(id, _)| *id).or((run == StructureRun::Remove).then_some("action.delete"));
                MenuItem { label: self.words(run, k), greyed: self.greyed(run, k), key: key.and_then(crate::shell::keymap::first_words) }
            })
            .collect()
    }
}
