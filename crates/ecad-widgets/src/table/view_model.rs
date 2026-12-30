//! The visible order: filter → group → sort over a source's keys.
//!
//! Built whole only on [`ViewModel::rebuild`] (first show, reload, a feed that rolled over). A
//! sort or grouping change re-reads one column; a filter keystroke re-reads nothing (each row's
//! search text is kept, lower-cased). [`ViewModel::patch`] re-reads only the touched keys and moves
//! each to its sorted place, by binary search.

use crate::prim::Tone;
use std::cmp::Ordering;
use std::collections::{BTreeSet, HashMap};

pub use ecad_model::naming::order::natural_cmp;
use ecad_model::naming::order::{self, Rank, RowRank};

use crate::table::source::{Cell, ColumnId, TableSource, Words};

/// Sort direction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dir {
    Asc,
    Desc,
}

/// One visible row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Row<K> {
    /// A group heading: the group's text, how many rows it holds (after the filter), those of the groups in it
    /// with them, whether it is open, and how many groups it is in.
    Group {
        label: String,
        count: usize,
        open: bool,
        depth: usize,
    },
    Item(K),
}

/// What a cell is sorted by.
fn rank(cell: &Cell, words: &Words) -> Rank {
    match cell {
        Cell::Number(v, _) | Cell::Quantity { value: v, .. } | Cell::Meter { value: v, .. } => Rank::Number(*v),
        Cell::Toggle(on) | Cell::Check(on) => Rank::Number(f64::from(u8::from(*on))),
        Cell::Empty | Cell::NotApplicable => Rank::Text(String::new()),
        // The worst first, then the rows with none.
        Cell::Mark { tone, .. } => Rank::Number(match tone {
            Tone::Error => 0.0,
            Tone::Warning => 1.0,
            _ => 2.0,
        }),
        c => Rank::Text(c.text(words).into_owned()),
    }
}

/// What the view keeps per row: not the values, only what sorts, groups, filters and tints it.
#[derive(Clone, Debug)]
struct Entry<K> {
    key: K,
    /// Its place in the source's order when last read.
    idx: usize,
    /// The groups it is in, from the top down ([`TableSource::group_levels`]).
    groups: Vec<String>,
    /// The group the source puts it in ([`TableSource::own_group`]).
    own: Option<&'static str>,
    sort: Option<Rank>,
    /// Its shown texts, lower-cased, for the search field.
    hay: String,
    /// The chips it passes (bit `i`: chip `i`).
    chips: u64,
    /// Each column's [`Cell::fingerprint`], in column order (the change tint compares them).
    prints: Vec<u64>,
}

/// The visible order of a table.
#[derive(Clone, Debug)]
pub struct ViewModel<K> {
    entries: HashMap<K, Entry<K>>,
    /// Every row (filtered or not) in sorted order.
    order: Vec<K>,
    /// The rows shown: filtered, grouped, collapsed groups folded.
    rows: Vec<Row<K>>,
    /// The search text, lower-cased.
    query: String,
    /// The chips switched on (bit `i`).
    chips_on: u64,
    /// Two chips or more show the rows that pass any of them, not only those that pass them all.
    any_of: bool,
    /// The source's [`TableSource::apart`] chip, as last laid out.
    apart: Option<usize>,
    group_by: Option<ColumnId>,
    sort: Option<(ColumnId, Dir)>,
    collapsed: BTreeSet<String>,
    /// The source's own groups that were opened: they are closed until then, but for a search.
    opened: BTreeSet<&'static str>,
    /// Every row that passes the filter, when some of them are in a closed group of the source's own.
    listed: Option<Vec<K>>,
    /// Some of the rows shown are group headings.
    headings: bool,
    /// The words non-text values are shown in (the language shown); a change rebuilds the rows.
    words: Words,
    /// Built whole ([`ViewModel::rebuild`]) this many times.
    pub builds: u64,
    /// Keys patched in place.
    pub patches: u64,
    /// Visible rows laid out again (filter, collapse, patch).
    pub layouts: u64,
    /// Rows that pass the filter (group headings left out, folded rows counted), kept at layout.
    items: usize,
}

impl<K> Default for ViewModel<K> {
    fn default() -> Self {
        Self {
            entries: HashMap::new(),
            order: Vec::new(),
            rows: Vec::new(),
            query: String::new(),
            chips_on: 0,
            any_of: false,
            apart: None,
            group_by: None,
            sort: None,
            collapsed: BTreeSet::new(),
            opened: BTreeSet::new(),
            listed: None,
            headings: false,
            words: Words::default(),
            builds: 0,
            patches: 0,
            layouts: 0,
            items: 0,
        }
    }
}

impl<K: Copy + Ord + std::hash::Hash + std::fmt::Debug> ViewModel<K> {
    /// The rows shown.
    pub fn rows(&self) -> &[Row<K>] {
        &self.rows
    }

    /// How many rows pass the filter (kept at layout, not counted per frame).
    pub fn item_count(&self) -> usize {
        self.items
    }

    /// The keys shown, in order (group headings left out). Built on each call: for a click or a
    /// key, not for every frame.
    pub fn visible_keys(&self) -> Vec<K> {
        self.rows
            .iter()
            .filter_map(|r| match r {
                Row::Item(k) => Some(*k),
                Row::Group { .. } => None,
            })
            .collect()
    }

    /// Every row the source has, sorted, before the filter.
    pub fn order(&self) -> &[K] {
        &self.order
    }

    /// Whether the view holds `key` (filtered or not).
    pub fn has(&self, key: K) -> bool {
        self.entries.contains_key(&key)
    }

    pub fn sort(&self) -> Option<(ColumnId, Dir)> {
        self.sort
    }

    pub fn group_by(&self) -> Option<ColumnId> {
        self.group_by
    }

    pub fn query(&self) -> &str {
        &self.query
    }

    pub fn chip_on(&self, chip: usize) -> bool {
        chip < 64 && self.chips_on & (1 << chip) != 0
    }

    /// Whether the chips are joined: more than one is on, so all of them or any of them can be asked for.
    pub fn joined(&self) -> bool {
        self.chips_on.count_ones() > 1
    }

    /// Whether joined chips show the rows that pass any of them.
    pub fn any_of(&self) -> bool {
        self.any_of
    }

    /// Show the rows that pass any of the chips that are on, or only those that pass them all.
    pub fn set_any_of<S: TableSource<Key = K>>(&mut self, src: &S, any_of: bool) {
        if any_of != self.any_of {
            self.any_of = any_of;
            self.layout(src);
        }
    }

    /// Whether any chip is on.
    pub fn any_chip(&self) -> bool {
        self.chips_on != 0
    }

    /// How many rows pass chip `chip`, whatever else is filtered: of the rows its [`TableSource::apart`] chip keeps in
    /// view, or of all for that chip itself.
    pub fn chip_count(&self, chip: usize) -> usize {
        if chip >= 64 {
            return 0;
        }
        let aside = self.apart.is_some_and(|a| self.chip_on(a));
        self.entries.values().filter(|e| e.chips & (1 << chip) != 0 && (self.apart == Some(chip) || self.is_apart(e) == aside)).count()
    }

    /// The rows shown and those in the closed groups of the source's own, in order: what the list holds. The groups of a
    /// column a person closed are left out.
    pub fn listed_keys(&self) -> Vec<K> {
        self.listed.clone().unwrap_or_else(|| self.visible_keys())
    }

    /// Whether some of the rows shown are group headings.
    pub fn has_headings(&self) -> bool {
        self.headings
    }

    /// Close the source's own groups again.
    pub fn close_own(&mut self) {
        self.opened.clear();
    }

    /// Open the source's own groups that `keys` are in.
    pub fn open_own<S: TableSource<Key = K>>(&mut self, src: &S, keys: &[K]) {
        let own: Vec<&'static str> = keys.iter().filter_map(|k| self.entries.get(k)?.own).collect();
        let before = self.opened.len();
        self.opened.extend(own);
        if self.opened.len() != before {
            self.layout(src);
        }
    }

    /// Whether the rows are in the source's own groups: a column's groups and a sort by one are the person's arrangement.
    fn by_own(&self) -> bool {
        self.group_by.is_none() && self.sort.is_none()
    }

    /// Whether group `g` is closed.
    fn is_closed(&self, g: &str) -> bool {
        if self.by_own() && self.query.is_empty() { !self.opened.contains(g) } else { self.collapsed.contains(g) }
    }

    /// Whether `e` stays out of the list until its chip is on.
    fn is_apart(&self, e: &Entry<K>) -> bool {
        self.apart.is_some_and(|a| a < 64 && e.chips & (1 << a) != 0)
    }

    /// How many rows the list has while no chip is on.
    pub fn plain_count(&self) -> usize {
        self.entries.values().filter(|e| !self.is_apart(e)).count()
    }

    /// How many rows the source has.
    pub fn row_count(&self) -> usize {
        self.entries.len()
    }

    /// The index of `key`'s row among the shown rows.
    pub fn row_of(&self, key: K) -> Option<usize> {
        self.rows.iter().position(|r| *r == Row::Item(key))
    }

    fn entry<S: TableSource<Key = K>>(&self, src: &S, key: K, idx: usize) -> Entry<K> {
        let cols = src.columns();
        let mut hay = String::new();
        let mut prints = Vec::with_capacity(cols.len());
        let mut groups = Vec::new();
        let mut sort = None;
        let (stays, own_words) = (src.rows_stay(), src.own_words());
        let searched = !own_words && (!stays || !self.query.is_empty());
        for c in cols {
            let arranged = self.group_by == Some(c.id) || self.sort.is_some_and(|(s, _)| s == c.id);
            if stays && !searched && !arranged {
                continue;
            }
            let cell = src.cell(key, c.id);
            if !stays {
                prints.push(cell.fingerprint());
            }
            let text = cell.value(&self.words);
            if searched && !text.is_empty() {
                hay.push_str(&text.to_lowercase());
                hay.push('\u{1f}');
            }
            if self.group_by == Some(c.id) {
                groups = src.group_levels(c.id, &text);
            }
            if self.sort.is_some_and(|(s, _)| s == c.id) {
                sort = Some(src.rank(key, c.id).unwrap_or_else(|| rank(&cell, &self.words)));
            }
        }
        if own_words && !self.query.is_empty() {
            hay = src.words(key);
        }
        // A group column the source does not show (Wires grouped by potential, Terminal blocks
        // by strip) is read for its text alone.
        if let Some(g) = self.group_by
            && !cols.iter().any(|c| c.id == g)
        {
            groups = src.group_levels(g, &src.cell(key, g).value(&self.words));
        }
        let mut chips = 0u64;
        for i in 0..src.chips().len().min(64) {
            if src.chip(key, i) {
                chips |= 1 << i;
            }
        }
        Entry { key, idx, groups, own: src.own_group(key), sort, hay, chips, prints }
    }

    fn cmp_entries(&self, a: &Entry<K>, b: &Entry<K>) -> Ordering {
        let descending = self.sort.is_some_and(|(_, d)| d == Dir::Desc);
        let (x, y) = (
            RowRank { headings: &a.groups, sorts: a.sort.as_slice(), at: a.idx },
            RowRank { headings: &b.groups, sorts: b.sort.as_slice(), at: b.idx },
        );
        order::rows(x, y, &[descending]).then(a.key.cmp(&b.key))
    }

    fn resort(&mut self) {
        let mut v: Vec<&Entry<K>> = self.order.iter().filter_map(|k| self.entries.get(k)).collect();
        v.sort_by(|a, b| self.cmp_entries(a, b));
        let order = v.iter().map(|e| e.key).collect();
        self.order = order;
    }

    /// Read every row from `src` and lay the view out (first show, reload, `Changed::All`).
    pub fn rebuild<S: TableSource<Key = K>>(&mut self, src: &S) {
        self.entries.clear();
        self.order.clear();
        for (i, k) in src.keys().iter().enumerate() {
            if self.entries.contains_key(k) {
                continue;
            }
            let e = self.entry(src, *k, i);
            self.entries.insert(*k, e);
            self.order.push(*k);
        }
        self.resort();
        self.builds += 1;
        self.layout(src);
    }

    /// Re-read the sort and group texts of every row (only those two columns) and sort again.
    fn reread_order<S: TableSource<Key = K>>(&mut self, src: &S) {
        let (group_by, sort) = (self.group_by, self.sort);
        let words = &self.words;
        for e in self.entries.values_mut() {
            e.groups = group_by.map(|c| src.group_levels(c, &src.cell(e.key, c).value(words))).unwrap_or_default();
            e.sort = sort.map(|(c, _)| src.rank(e.key, c).unwrap_or_else(|| rank(&src.cell(e.key, c), words)));
        }
        self.resort();
        self.layout(src);
    }

    /// Sort by a column (`None`: the source's order).
    pub fn set_sort<S: TableSource<Key = K>>(&mut self, src: &S, sort: Option<(ColumnId, Dir)>) {
        if self.sort != sort {
            self.sort = sort;
            self.reread_order(src);
        }
    }

    /// Group by a column (`None`: no groups).
    pub fn set_group<S: TableSource<Key = K>>(&mut self, src: &S, group_by: Option<ColumnId>) {
        if self.group_by != group_by {
            self.group_by = group_by;
            self.collapsed.clear();
            self.reread_order(src);
        }
    }

    /// Group by the first column that takes groups, then by each other in turn, then by none.
    pub fn group_next<S: TableSource<Key = K>>(&mut self, src: &S) {
        let mut cols = src.columns().iter().filter(|c| c.groupable).map(|c| c.id);
        let next = match self.group_by {
            None => cols.next(),
            Some(g) => cols.skip_while(|c| *c != g).nth(1),
        };
        self.set_group(src, next);
    }

    /// The search text (matched without case against every shown text).
    /// The words non-text values are shown in.
    pub fn words(&self) -> &Words {
        &self.words
    }

    /// Show non-text values in `words` (the language shown); a change reads every row again, so the
    /// filter, the groups and the sort follow the language.
    pub fn set_words<S: TableSource<Key = K>>(&mut self, src: &S, words: Words) {
        if words != self.words {
            self.words = words;
            self.rebuild(src);
        }
    }

    pub fn set_query<S: TableSource<Key = K>>(&mut self, src: &S, query: &str) {
        let q = query.trim().to_lowercase();
        if q != self.query {
            // Rows that stay as they are, and a source's own words, are read when the first search needs them.
            let unread = self.query.is_empty();
            self.query = q;
            if unread && src.own_words() {
                self.entries.values_mut().for_each(|e| e.hay = src.words(e.key));
            } else if unread && src.rows_stay() {
                let keys: Vec<K> = self.entries.keys().copied().collect();
                for k in keys {
                    let idx = self.entries.get(&k).map_or(0, |e| e.idx);
                    let e = self.entry(src, k, idx);
                    self.entries.insert(k, e);
                }
            }
            self.layout(src);
        }
    }

    /// Switch chip `chip` on or off.
    pub fn set_chip<S: TableSource<Key = K>>(&mut self, src: &S, chip: usize, on: bool) {
        if chip >= 64 {
            return;
        }
        let mask = if on { self.chips_on | (1 << chip) } else { self.chips_on & !(1 << chip) };
        if mask != self.chips_on {
            self.chips_on = mask;
            self.layout(src);
        }
    }

    /// Bring `keys` into view: no search, no chip but the one that shows rows kept apart, and no group folded.
    pub fn uncover<S: TableSource<Key = K>>(&mut self, src: &S, keys: &[K]) {
        let apart = keys.iter().filter_map(|k| self.entries.get(k)).any(|e| self.is_apart(e));
        self.chips_on = self.apart.filter(|_| apart).map_or(0, |a| 1 << a);
        self.query.clear();
        self.collapsed.clear();
        self.opened.extend(keys.iter().filter_map(|k| self.entries.get(k)?.own));
        self.layout(src);
    }

    /// Open or fold a group.
    pub fn toggle_group<S: TableSource<Key = K>>(&mut self, src: &S, label: &str) {
        if self.by_own() && self.query.is_empty() {
            let own = self.entries.values().find_map(|e| e.own.filter(|g| *g == label));
            if let Some(g) = own
                && !self.opened.remove(g)
            {
                self.opened.insert(g);
            }
        } else if !self.collapsed.remove(label) {
            self.collapsed.insert(label.to_string());
        }
        self.layout(src);
    }

    /// Re-read `keys` from `src` and move each to its sorted place (added, changed, removed): no
    /// other row's cells are read. Every row's place in the source's order is refreshed in one pass
    /// over [`TableSource::keys`] (no cell reads), so a source that reordered (a renamed device
    /// re-sorted in its list) keeps its order with no sort column too. Returns the cells whose look
    /// changed, for the change tint.
    pub fn patch<S: TableSource<Key = K>>(&mut self, src: &S, keys: &[K]) -> Vec<(K, ColumnId)> {
        let touched: BTreeSet<K> = keys.iter().copied().collect();
        let mut old: HashMap<K, Entry<K>> = HashMap::with_capacity(touched.len());
        for k in &touched {
            if let Some(e) = self.entries.remove(k) {
                old.insert(*k, e);
            }
        }
        if !old.is_empty() {
            self.order.retain(|x| !touched.contains(x));
        }
        // One pass over the source's order: each row's place in it now.
        let pos: HashMap<K, usize> = src.keys().iter().enumerate().map(|(i, k)| (*k, i)).collect();
        let mut moved = false;
        for e in self.entries.values_mut() {
            if let Some(i) = pos.get(&e.key)
                && e.idx != *i
            {
                e.idx = *i;
                moved = true;
            }
        }
        let mut changed = Vec::new();
        for k in &touched {
            self.patches += 1;
            let Some(idx) = pos.get(k).copied().filter(|_| src.contains(*k)) else { continue };
            let new = self.entry(src, *k, idx);
            if let Some(old) = old.get(k) {
                let cols = src.columns();
                for (i, (a, b)) in old.prints.iter().zip(&new.prints).enumerate() {
                    if a != b
                        && let Some(c) = cols.get(i)
                    {
                        changed.push((*k, c.id));
                    }
                }
            }
            if moved {
                self.order.push(*k);
            } else {
                let at = self.order.partition_point(|x| self.entries.get(x).is_some_and(|e| self.cmp_entries(e, &new) == Ordering::Less));
                self.order.insert(at, *k);
            }
            self.entries.insert(*k, new);
        }
        if moved {
            self.resort();
        }
        self.layout(src);
        changed
    }

    fn passes<S: TableSource<Key = K>>(&self, src: &S, e: &Entry<K>) -> bool {
        let chips = if self.any_of && self.joined() { e.chips & self.chips_on != 0 } else { e.chips & self.chips_on == self.chips_on };
        if !chips || (self.is_apart(e) && !self.apart.is_some_and(|a| self.chip_on(a))) {
            return false;
        }
        if self.query.is_empty() {
            return true;
        }
        src.matches(e.key, &self.query).unwrap_or_else(|| e.hay.contains(&self.query))
    }

    /// Lay the shown rows out from the sorted order: filter, then group headings, folding closed
    /// groups. Reads nothing from the source but its own match rule.
    fn layout<S: TableSource<Key = K>>(&mut self, src: &S) {
        self.apart = src.apart();
        let mut rows = Vec::with_capacity(self.order.len());
        // The groups the row at hand is in: each one's text, its heading's row (none under a folded group) and its count.
        let mut within: Vec<(&str, Option<usize>, usize)> = Vec::new();
        let mut items = 0usize;
        fn close<K>(rows: &mut [Row<K>], within: &mut Vec<(&str, Option<usize>, usize)>, keep: usize) {
            for (_, at, n) in within.drain(keep..) {
                if let Some(Row::Group { count, .. }) = at.and_then(|at| rows.get_mut(at)) {
                    *count = n;
                }
            }
        }
        let passing: Vec<&Entry<K>> = self.order.iter().filter_map(|k| self.entries.get(k)).filter(|e| self.passes(src, e)).collect();
        // One row alone in a group of the source's own is itself.
        let mut own: HashMap<&'static str, usize> = HashMap::new();
        for g in passing.iter().filter(|_| self.by_own()).filter_map(|e| e.own) {
            *own.entry(g).or_default() += 1;
        }
        own.retain(|_, n| *n > 1);
        let mut folded = false;
        for e in &passing {
            items += 1;
            let groups: Vec<&str> = match e.own.filter(|g| own.contains_key(g)) {
                Some(g) => vec![g],
                None => e.groups.iter().map(String::as_str).collect(),
            };
            let shared = within.iter().zip(&groups).take_while(|((g, ..), own)| g == *own).count();
            close(&mut rows, &mut within, shared);
            for (depth, g) in groups.iter().enumerate().skip(shared) {
                let shown = within.iter().all(|(g, ..)| !self.is_closed(g));
                within.push((g, shown.then_some(rows.len()), 0));
                if shown {
                    rows.push(Row::Group { label: (*g).to_string(), count: 0, open: !self.is_closed(g), depth });
                }
            }
            within.iter_mut().for_each(|(.., n)| *n += 1);
            if within.iter().all(|(g, ..)| !self.is_closed(g)) {
                rows.push(Row::Item(e.key));
            } else {
                folded = true;
            }
        }
        close(&mut rows, &mut within, 0);
        // A group with nothing in it stands where its name comes among the others.
        for g in self.group_by.filter(|_| self.query.is_empty() && self.chips_on == 0).map(|c| src.empty_groups(c)).unwrap_or_default() {
            let top = |r: &Row<K>| if let Row::Group { label, depth: 0, .. } = r { Some(label.clone()) } else { None };
            if rows.iter().filter_map(top).any(|l| l == g) {
                continue;
            }
            let at = rows.iter().position(|r| top(r).is_some_and(|l| l > g)).unwrap_or(rows.len());
            rows.insert(at, Row::Group { open: !self.is_closed(&g), label: g, count: 0, depth: 0 });
        }
        let listed = (folded && !own.is_empty()).then(|| passing.iter().map(|e| e.key).collect());
        self.listed = listed;
        self.headings = rows.iter().any(|r| matches!(r, Row::Group { .. }));
        self.rows = rows;
        self.items = items;
        self.layouts += 1;
    }
}
