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

/// How one column sorts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct By {
    pub descending: bool,
    /// Blanks stand after every value, whichever way it sorts; else they are the lowest value.
    pub blanks_last: bool,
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

/// The order of rows `a` and `b`, each sort as `by` says.
pub fn rows(a: RowRank<'_>, b: RowRank<'_>, by: &[By]) -> Ordering {
    let sorted = a.sorts.iter().zip(b.sorts).zip(by).map(|((x, y), by)| match (x.is_blank(), y.is_blank()) {
        (x, y) if by.blanks_last && x != y => x.cmp(&y),
        _ if by.descending => y.cmp(x),
        _ => x.cmp(y),
    });
    headings(a.headings, b.headings).then_with(|| sorted.into_iter().find(|o| *o != Ordering::Equal).unwrap_or(Ordering::Equal)).then(a.at.cmp(&b.at))
}

/// A heading before those in it, and those under one heading in natural order.
fn headings(a: &[String], b: &[String]) -> Ordering {
    let differs = a.iter().zip(b).map(|(x, y)| natural_cmp(x, y)).find(|o| *o != Ordering::Equal);
    differs.unwrap_or_else(|| a.len().cmp(&b.len()))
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
        ];
        let order = |by: [By; 2]| {
            let mut at: Vec<usize> = (0..rows_in.len()).collect();
            let rank = |i: usize| RowRank { headings: &rows_in[i].0, sorts: &rows_in[i].1, at: i };
            at.sort_by(|a, b| rows(rank(*a), rank(*b), &by));
            at
        };
        let (up, down) = (By::default(), By { descending: true, blanks_last: false });
        assert_eq!(order([up, up]), [1, 2, 3, 0], "a blank is the lowest value");
        assert_eq!(order([up, down]), [1, 3, 2, 0]);
        let last = |descending| By { descending, blanks_last: true };
        assert_eq!(order([last(false), up]), [2, 3, 1, 0]);
        assert_eq!(order([last(true), up]), [2, 3, 1, 0], "last whichever way it sorts");
    }
}
