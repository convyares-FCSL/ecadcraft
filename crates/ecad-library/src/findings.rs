//! What is wrong in a library, for a person to put right.

use std::fmt;
use std::ops::Range;
use std::sync::Arc;

pub use crate::rules::Weight;

/// The most findings kept one by one. The rest are counted.
pub const MOST: usize = 1000;

/// Where in a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// The whole of it.
    File,
    /// A line of a text file, from 1.
    Line(u32),
    /// A row of a table, as a spreadsheet numbers it: the head is row 1.
    Row(u32),
    Column(u32),
    Cell {
        row: u32,
        column: u32,
    },
}

/// One thing that is wrong, or worth knowing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    pub weight: Weight,
    /// From the top of the library, with `/` between folders.
    pub file: Arc<str>,
    pub place: Place,
    pub what: String,
    /// What to write or do; empty where there is nothing to say.
    pub write: String,
}

/// `parts/breakers.csv, column 8: rated_current has no unit. Write rated_current (A).`
impl fmt::Display for Finding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.file)?;
        match self.place {
            Place::File => {}
            Place::Line(n) => write!(f, ", line {n}")?,
            Place::Row(n) => write!(f, ", row {n}")?,
            Place::Column(n) => write!(f, ", column {n}")?,
            Place::Cell { row, column } => write!(f, ", row {row}, column {column}")?,
        }
        write!(f, ": {}.", self.what.trim_end_matches('.'))?;
        if self.write.is_empty() { Ok(()) } else { write!(f, " {}.", self.write.trim_end_matches('.')) }
    }
}

/// The findings of one library, in the order they were met.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Findings {
    kept: Vec<Finding>,
    counts: [usize; 3],
}

impl Findings {
    /// Those kept: every refusal, and the first [`MOST`].
    pub fn kept(&self) -> &[Finding] {
        &self.kept
    }

    /// How many there are of `weight`, kept or not.
    pub fn count(&self, weight: Weight) -> usize {
        self.counts[weight as usize]
    }

    /// Whether the library can't be used.
    pub fn refused(&self) -> bool {
        self.count(Weight::Refused) > 0
    }

    /// Puts those of `other` after these.
    pub(crate) fn extend(&mut self, other: Findings) {
        for (count, more) in self.counts.iter_mut().zip(other.counts) {
            *count += more;
        }
        for f in other.kept {
            if self.kept.len() < MOST || f.weight == Weight::Refused {
                self.kept.push(f);
            }
        }
    }

    pub(crate) fn say(&mut self, weight: Weight, at: (&Arc<str>, Place), what: impl Into<String>, write: impl Into<String>) {
        self.counts[weight as usize] += 1;
        if self.kept.len() < MOST || weight == Weight::Refused {
            // A file's own text may be in it, and nothing in that may steer the terminal it is shown in.
            let plain = |t: String| if t.contains(char::is_control) { t.replace(char::is_control, " ") } else { t };
            self.kept.push(Finding { weight, file: at.0.clone(), place: at.1, what: plain(what.into()), write: plain(write.into()) });
        }
    }
}

/// The line byte `at` of `text` is in; the whole file for a fault with no place in it.
pub(crate) fn line(text: &str, at: &Range<usize>) -> Place {
    if at.is_empty() && at.start == 0 {
        return Place::File;
    }
    let before = text.as_bytes().get(..at.start.min(text.len())).unwrap_or_default();
    Place::Line(u32::try_from(before.iter().filter(|b| **b == b'\n').count()).unwrap_or(u32::MAX).saturating_add(1))
}
