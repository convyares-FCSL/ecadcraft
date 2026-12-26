//! The BOM by location rolled up to a level (that of the ready-made parts list): what is in the locations under one of that level is listed as
//! that location's. The kept sets stay by the devices' own locations; they are joined as the BOM is read.

use std::borrow::Cow;

use super::*;

/// The entries of each row of the BOM by location.
type Sets = BTreeMap<(LocKey, PartKey), BTreeSet<EntrySort>>;

impl ReportModels {
    /// The location the BOM lists what is at `location` under: the location itself, or the one above it at the level the BOM
    /// is rolled up to.
    pub(super) fn listed_at<'a>(&self, location: Option<&'a str>) -> Option<&'a str> {
        location.map(|l| crate::defaults::bom::place(self.view.setup.roll_up, l))
    }

    fn is_rolled_up(&self) -> bool {
        self.view.setup.roll_up.level().is_some()
    }

    /// The heading `key`'s rows are listed under.
    pub(super) fn gathered_key(&self, key: &LocKey) -> LocKey {
        LocKey { section: key.section, ..loc_key(self.listed_at(key.location().as_deref())) }
    }

    /// `row` where the BOM lists it.
    pub(super) fn gathered_row(&self, row: BomRow) -> BomRow {
        BomRow { location: self.listed_at(row.location.as_deref()).map(str::to_string), ..row }
    }

    /// `sets` with those that the BOM lists as one row joined.
    pub(super) fn gathered<'a>(&self, sets: &'a Sets) -> Cow<'a, Sets> {
        if !self.is_rolled_up() {
            return Cow::Borrowed(sets);
        }
        let mut out = Sets::new();
        for ((at, part), set) in sets {
            out.entry((self.gathered_key(at), part.clone())).or_default().extend(set.iter().cloned());
        }
        Cow::Owned(out)
    }

    /// How many rows `sets` make at each heading: `kept`, the count of them as they are, unless the BOM is rolled up.
    pub(super) fn set_counts(&self, sets: &Sets, kept: &BTreeMap<LocKey, usize>) -> BTreeMap<LocKey, usize> {
        if !self.is_rolled_up() {
            return kept.clone();
        }
        let rows: BTreeSet<(LocKey, &PartKey)> = sets.keys().map(|(at, part)| (self.gathered_key(at), part)).collect();
        rows.into_iter().fold(BTreeMap::new(), |mut n, (at, _)| {
            *n.entry(at).or_default() += 1;
            n
        })
    }
}
