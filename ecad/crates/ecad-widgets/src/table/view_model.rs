//! The visible order: filter → group → sort over a source's keys.
//!
//! Built whole only on [`ViewModel::rebuild`] (first show, reload, a feed that rolled over). A
//! sort or grouping change re-reads one column; a filter keystroke re-reads nothing (each row's
//! search text is kept, lower-cased). [`ViewModel::patch`] re-reads only the touched keys and moves
//! each to its sorted place, by binary search.

use std::cmp::Ordering;
use std::collections::{BTreeSet, HashMap};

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

/// What a row is sorted by.
#[derive(Clone, Debug, PartialEq)]
enum SortVal {
    None,
    Num(f64),
    Text(String),
}

impl SortVal {
    fn of(cell: &Cell, words: &Words) -> SortVal {
        match cell {
            Cell::Number(v, _) | Cell::Quantity { value: v, .. } | Cell::Meter { value: v, .. } => SortVal::Num(*v),
            Cell::Toggle(on) | Cell::Check(on) => SortVal::Num(f64::from(u8::from(*on))),
            Cell::Empty => SortVal::Text(String::new()),
            c => SortVal::Text(c.text(words).into_owned()),
        }
    }

    fn cmp(&self, other: &SortVal) -> Ordering {
        match (self, other) {
            (SortVal::None, SortVal::None) => Ordering::Equal,
            (SortVal::Num(a), SortVal::Num(b)) => a.total_cmp(b),
            (SortVal::Text(a), SortVal::Text(b)) => natural_cmp(a, b),
            (SortVal::Num(_), SortVal::Text(_)) => Ordering::Less,
            (SortVal::Text(_), SortVal::Num(_)) => Ordering::Greater,
            (SortVal::None, _) => Ordering::Less,
            (_, SortVal::None) => Ordering::Greater,
        }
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
    sort: SortVal,
    /// Its shown texts, lower-cased, for the search field.
    hay: String,
    /// The chips it passes (bit `i`: chip `i`).
    chips: u64,
    /// Each column's [`Cell::fingerprint`], in column order (the change tint compares them).
    prints: Vec<u64>,
}

/// Natural order: digit runs compare by value, so `-K2` comes before `-K10`; ASCII letters compare
/// without case, then the strings as written, so the order is total. Allocates nothing.
pub fn natural_cmp(a: &str, b: &str) -> Ordering {
    let (x, y) = (a.as_bytes(), b.as_bytes());
    let (mut i, mut j) = (0usize, 0usize);
    loop {
        match (x.get(i).copied(), y.get(j).copied()) {
            (None, None) => return a.cmp(b),
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(c), Some(d)) if c.is_ascii_digit() && d.is_ascii_digit() => {
                let run = |s: &[u8], from: usize| {
                    let end = s.iter().skip(from).position(|c| !c.is_ascii_digit()).map_or(s.len(), |n| from + n);
                    let start = s.iter().take(end).skip(from).position(|c| *c != b'0').map_or(end, |n| from + n);
                    (start, end)
                };
                let ((sa, ea), (sb, eb)) = (run(x, i), run(y, j));
                let (na, nb) = (x.get(sa..ea).unwrap_or_default(), y.get(sb..eb).unwrap_or_default());
                let o = na.len().cmp(&nb.len()).then_with(|| na.cmp(nb));
                if o != Ordering::Equal {
                    return o;
                }
                (i, j) = (ea, eb);
            }
            (Some(c), Some(d)) => {
                let o = c.to_ascii_lowercase().cmp(&d.to_ascii_lowercase());
                if o != Ordering::Equal {
                    return o;
                }
                i += 1;
                j += 1;
            }
        }
    }
}

/// A group before those in it, and those of one group in natural order.
fn cmp_groups(a: &[String], b: &[String]) -> Ordering {
    let differs = a.iter().zip(b).map(|(x, y)| natural_cmp(x, y)).find(|o| *o != Ordering::Equal);
    differs.unwrap_or_else(|| a.len().cmp(&b.len()))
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
    /// The source's [`TableSource::apart`] chip, as last laid out.
    apart: Option<usize>,
    group_by: Option<ColumnId>,
    sort: Option<(ColumnId, Dir)>,
    collapsed: BTreeSet<String>,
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
            apart: None,
            group_by: None,
            sort: None,
            collapsed: BTreeSet::new(),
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
        let mut sort = SortVal::None;
        let stays = src.rows_stay();
        let searched = !stays || !self.query.is_empty();
        for c in cols {
            let arranged = self.group_by == Some(c.id) || self.sort.is_some_and(|(s, _)| s == c.id);
            if !searched && !arranged {
                continue;
            }
            let cell = src.cell(key, c.id);
            if !stays {
                prints.push(cell.fingerprint());
            }
            let text = cell.text(&self.words);
            if searched && !text.is_empty() {
                hay.push_str(&text.to_lowercase());
                hay.push('\u{1f}');
            }
            if self.group_by == Some(c.id) {
                groups = src.group_levels(c.id, &text);
            }
            if self.sort.is_some_and(|(s, _)| s == c.id) {
                sort = SortVal::of(&cell, &self.words);
            }
        }
        // A group column the source does not show (Wires grouped by potential, Terminal blocks
        // by strip) is read for its text alone.
        if let Some(g) = self.group_by
            && !cols.iter().any(|c| c.id == g)
        {
            groups = src.group_levels(g, &src.cell(key, g).text(&self.words));
        }
        let mut chips = 0u64;
        for i in 0..src.chips().len().min(64) {
            if src.chip(key, i) {
                chips |= 1 << i;
            }
        }
        Entry { key, idx, groups, sort, hay, chips, prints }
    }

    fn cmp_entries(&self, a: &Entry<K>, b: &Entry<K>) -> Ordering {
        let dir = self.sort.map_or(Dir::Asc, |(_, d)| d);
        let by_sort = match dir {
            Dir::Asc => a.sort.cmp(&b.sort),
            Dir::Desc => b.sort.cmp(&a.sort),
        };
        cmp_groups(&a.groups, &b.groups).then(by_sort).then(a.idx.cmp(&b.idx)).then(a.key.cmp(&b.key))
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
            e.groups = group_by.map(|c| src.group_levels(c, &src.cell(e.key, c).text(words))).unwrap_or_default();
            e.sort = sort.map_or(SortVal::None, |(c, _)| SortVal::of(&src.cell(e.key, c), words));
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
            // Rows that stay as they are have their texts made when the first search reads them.
            let unread = self.query.is_empty() && src.rows_stay();
            self.query = q;
            if unread {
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

    /// Open or fold a group.
    pub fn toggle_group<S: TableSource<Key = K>>(&mut self, src: &S, label: &str) {
        if !self.collapsed.remove(label) {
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
        if e.chips & self.chips_on != self.chips_on || (self.is_apart(e) && !self.apart.is_some_and(|a| self.chip_on(a))) {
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
        let mut within: Vec<(&String, Option<usize>, usize)> = Vec::new();
        let mut items = 0usize;
        fn close<K>(rows: &mut [Row<K>], within: &mut Vec<(&String, Option<usize>, usize)>, keep: usize) {
            for (_, at, n) in within.drain(keep..) {
                if let Some(Row::Group { count, .. }) = at.and_then(|at| rows.get_mut(at)) {
                    *count = n;
                }
            }
        }
        for k in &self.order {
            let Some(e) = self.entries.get(k) else { continue };
            if !self.passes(src, e) {
                continue;
            }
            items += 1;
            let shared = within.iter().zip(&e.groups).take_while(|((g, ..), own)| g == own).count();
            close(&mut rows, &mut within, shared);
            for (depth, g) in e.groups.iter().enumerate().skip(shared) {
                let shown = within.iter().all(|(g, ..)| !self.collapsed.contains(*g));
                within.push((g, shown.then_some(rows.len()), 0));
                if shown {
                    rows.push(Row::Group { label: g.clone(), count: 0, open: !self.collapsed.contains(g), depth });
                }
            }
            within.iter_mut().for_each(|(.., n)| *n += 1);
            if within.iter().all(|(g, ..)| !self.collapsed.contains(*g)) {
                rows.push(Row::Item(*k));
            }
        }
        close(&mut rows, &mut within, 0);
        self.rows = rows;
        self.items = items;
        self.layouts += 1;
    }
}
