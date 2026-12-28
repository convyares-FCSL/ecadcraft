//! The order of a list's rows: under their headings, then by what they are sorted by, then as they came.
//!
//! The lists on screen and the reports both put their rows in order here, so the same choices give the same order in both.

use std::cmp::Ordering;

/// What a cell is sorted by.
#[derive(Debug, Clone, PartialEq)]
pub enum Rank {
    /// Before every text.
    Number(f64),
    /// In natural order; empty for a blank.
    Text(String),
}

impl Rank {
    fn is_blank(&self) -> bool {
        matches!(self, Rank::Text(t) if t.is_empty())
    }

    fn cmp(&self, other: &Rank) -> Ordering {
        match (self, other) {
            (Rank::Number(a), Rank::Number(b)) => a.total_cmp(b),
            (Rank::Text(a), Rank::Text(b)) => natural_cmp(a, b),
            (Rank::Number(_), Rank::Text(_)) => Ordering::Less,
            (Rank::Text(_), Rank::Number(_)) => Ordering::Greater,
        }
    }
}

/// What puts one row in its place.
#[derive(Debug, Clone, Copy)]
pub struct RowRank<'a> {
    /// The headings it is under, from the top down.
    pub headings: &'a [String],
    /// What it is sorted by, the first first.
    pub sorts: &'a [Rank],
    /// Its place among the rows as they came.
    pub at: usize,
}

/// The order of rows `a` and `b`, each sort up, or down where `descending` says so. A blank stands after every value,
/// whichever way it sorts.
pub fn rows(a: RowRank<'_>, b: RowRank<'_>, descending: &[bool]) -> Ordering {
    let sorted = a.sorts.iter().zip(b.sorts).zip(descending).map(|((x, y), down)| match (x.is_blank(), y.is_blank()) {
        (x, y) if x != y => x.cmp(&y),
        _ if *down => y.cmp(x),
        _ => x.cmp(y),
    });
    headings(a.headings, b.headings).then_with(|| sorted.into_iter().find(|o| *o != Ordering::Equal).unwrap_or(Ordering::Equal)).then(a.at.cmp(&b.at))
}

/// A heading before those in it, and those under one heading in natural order, a blank one last.
fn headings(a: &[String], b: &[String]) -> Ordering {
    let differs = a.iter().zip(b).map(|(x, y)| x.is_empty().cmp(&y.is_empty()).then_with(|| natural_cmp(x, y))).find(|o| *o != Ordering::Equal);
    differs.unwrap_or_else(|| a.len().cmp(&b.len()))
}

/// The run of digits of `s` at `from`: where its value starts, after any zeros, and where it ends.
fn digits(s: &[u8], from: usize) -> (usize, usize) {
    let (mut start, mut end) = (from, from);
    while let Some(c) = s.get(end)
        && c.is_ascii_digit()
    {
        if *c == b'0' && start == end {
            start += 1;
        }
        end += 1;
    }
    (start, end)
}

/// Natural order: digit runs compare by value, so `-K2` comes before `-K10`; ASCII letters compare
/// without case, then the strings as written, so the order is total. Allocates nothing.
pub fn natural_cmp(a: &str, b: &str) -> Ordering {
    // Rows of one group compare the same heading each time.
    if a == b {
        return Ordering::Equal;
    }
    let (x, y) = (a.as_bytes(), b.as_bytes());
    let (mut i, mut j) = (0usize, 0usize);
    loop {
        match (x.get(i).copied(), y.get(j).copied()) {
            (None, None) => return a.cmp(b),
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(c), Some(d)) if c.is_ascii_digit() && d.is_ascii_digit() => {
                let ((sa, ea), (sb, eb)) = (digits(x, i), digits(y, j));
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_go_by_heading_then_each_sort_then_as_they_came() {
        let text = |t: &str| Rank::Text(t.into());
        let rows_in = [
            (vec!["-K10".to_string()], vec![text("BN"), Rank::Number(1.5)]),
            (vec!["-K2".to_string()], vec![text(""), Rank::Number(1.0)]),
            (vec!["-K2".to_string()], vec![text("BU"), Rank::Number(0.75)]),
            (vec!["-K2".to_string()], vec![text("BU"), Rank::Number(2.5)]),
            (vec![String::new()], vec![text("BK"), Rank::Number(1.0)]),
        ];
        let order = |down: [bool; 2]| {
            let mut at: Vec<usize> = (0..rows_in.len()).collect();
            let rank = |i: usize| RowRank { headings: &rows_in[i].0, sorts: &rows_in[i].1, at: i };
            at.sort_by(|a, b| rows(rank(*a), rank(*b), &down));
            at
        };
        assert_eq!(order([false, false]), [2, 3, 1, 0, 4], "a blank is last, and so is a blank heading");
        assert_eq!(order([false, true]), [3, 2, 1, 0, 4]);
        assert_eq!(order([true, false]), [2, 3, 1, 0, 4], "last whichever way it sorts");
    }
}
