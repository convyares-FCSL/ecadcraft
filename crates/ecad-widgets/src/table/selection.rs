//! Multi-select: a set of keys, so it survives sort and filter. Click selects one,
//! Ctrl-click toggles, Shift-click selects the range from the anchor in the shown order, Ctrl+A
//! selects every shown row, ↑ and ↓ move (with Shift, extend).

use std::collections::BTreeSet;

use egui::Modifiers;

/// The selected rows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Selection<K: Ord> {
    keys: BTreeSet<K>,
    /// Where a Shift-click range starts.
    anchor: Option<K>,
    /// The row the keyboard is on.
    cursor: Option<K>,
    /// Rows were picked and the table has not been drawn since: it brings the first of them into view.
    picked: bool,
}

impl<K: Ord> Default for Selection<K> {
    fn default() -> Self {
        Self { keys: BTreeSet::new(), anchor: None, cursor: None, picked: false }
    }
}

impl<K: Copy + Ord> Selection<K> {
    pub fn keys(&self) -> &BTreeSet<K> {
        &self.keys
    }

    pub fn contains(&self, k: K) -> bool {
        self.keys.contains(&k)
    }

    pub fn is_empty(&self) -> bool {
        self.keys.is_empty()
    }

    pub fn cursor(&self) -> Option<K> {
        self.cursor
    }

    /// The selection in the shown order (rows filtered out are kept but not listed first).
    pub fn in_order(&self, shown: &[K]) -> Vec<K> {
        let mut out: Vec<K> = shown.iter().copied().filter(|k| self.keys.contains(k)).collect();
        out.extend(self.keys.iter().copied().filter(|k| !shown.contains(k)));
        out
    }

    /// Select only `k`.
    pub fn click(&mut self, k: K) {
        self.keys.clear();
        self.keys.insert(k);
        self.anchor = Some(k);
        self.cursor = Some(k);
        self.picked = true;
    }

    /// A click on row `k` with `keys` held, in `shown`'s order: Shift selects the range, Ctrl toggles, neither selects one.
    pub fn press(&mut self, k: K, keys: Modifiers, shown: &[K]) {
        if keys.shift {
            self.extend_to(k, shown);
        } else if keys.command {
            self.toggle(k);
        } else {
            self.click(k);
        }
    }

    /// Row `k` is taken hold of, for a drag or its menu: what is selected stays when `k` is part of it, else only `k` is.
    pub fn hold(&mut self, k: K) {
        if !self.contains(k) {
            self.click(k);
        }
    }

    /// Add or remove `k`.
    pub fn toggle(&mut self, k: K) {
        if !self.keys.remove(&k) {
            self.keys.insert(k);
        }
        self.anchor = Some(k);
        self.cursor = Some(k);
    }

    /// Select from the anchor to `k` in `shown`'s order (only `k` when there is no anchor shown).
    pub fn extend_to(&mut self, k: K, shown: &[K]) {
        let from = self.anchor.and_then(|a| shown.iter().position(|x| *x == a));
        let to = shown.iter().position(|x| *x == k);
        match (from, to) {
            (Some(a), Some(b)) => {
                self.keys.clear();
                let (lo, hi) = if a <= b { (a, b) } else { (b, a) };
                self.keys.extend(shown.iter().skip(lo).take(hi - lo + 1).copied());
                self.cursor = Some(k);
            }
            _ => self.click(k),
        }
    }

    /// Select every shown row.
    pub fn all(&mut self, shown: &[K]) {
        self.keys = shown.iter().copied().collect();
        self.anchor = shown.first().copied();
        self.cursor = shown.last().copied();
    }

    /// Move the cursor `by` rows in `shown` (−1 up, +1 down), selecting it; with `extend`, the
    /// range from the anchor. Returns the new cursor.
    pub fn step(&mut self, shown: &[K], by: isize, extend: bool) -> Option<K> {
        let at = self.cursor.and_then(|c| shown.iter().position(|x| *x == c));
        let next = match at {
            Some(i) => i.saturating_add_signed(by).min(shown.len().saturating_sub(1)),
            None if by < 0 => shown.len().saturating_sub(1),
            None => 0,
        };
        let k = *shown.get(next)?;
        if extend {
            self.extend_to(k, shown)
        } else {
            self.click(k)
        }
        Some(k)
    }

    /// Set the selection to `keys` (from the page), the cursor on the first. The table brings the first of them into view.
    pub fn set(&mut self, keys: impl IntoIterator<Item = K>) {
        self.keep(keys);
        self.picked = !self.keys.is_empty();
    }

    /// The rows picked are at `keys` now that the rows were read again: the list stays where the person left it.
    pub fn keep(&mut self, keys: impl IntoIterator<Item = K>) {
        self.keys = keys.into_iter().collect();
        self.anchor = self.keys.first().copied();
        self.cursor = self.anchor;
    }

    /// Whether rows were picked since this was last asked.
    pub(crate) fn take_picked(&mut self) -> bool {
        std::mem::take(&mut self.picked)
    }

    /// Drop keys that are no longer rows.
    pub fn retain(&mut self, mut alive: impl FnMut(K) -> bool) {
        self.keys.retain(|k| alive(*k));
        if self.anchor.is_some_and(|k| !alive(k)) {
            self.anchor = None;
        }
        if self.cursor.is_some_and(|k| !alive(k)) {
            self.cursor = None;
        }
    }

    /// Follow rows whose keys moved: each key becomes what `to` gives, or is dropped.
    pub fn remap(&mut self, mut to: impl FnMut(K) -> Option<K>) {
        self.keys = self.keys.iter().filter_map(|k| to(*k)).collect();
        self.anchor = self.anchor.and_then(&mut to);
        self.cursor = self.cursor.and_then(&mut to);
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }
}
