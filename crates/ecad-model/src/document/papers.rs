//! The papers a sheet can be: their sizes, the grid a sheet of each has, and what a printer calls them.
//!
//! # Semantics
//! - One list for the sheets a page is drawn on and the papers they print on: the table `library/base/papers.csv` ([`PAPERS`]), read once.
//! - A paper ([`PaperRow`]) has its true size. A sheet is stored in whole millimetres, so each side is rounded for it ([`Preset`]).
//! - Each paper is two sheets, landscape and then portrait, whose grid is turned with it.
//! - What a cell of the table may be is said here ([`PaperRow::set`]), for the reader of libraries too.
//!
//! Excluded: how a sheet is written and stored (`crate::document::sheet`).

use std::sync::OnceLock;

use crate::document::sheet::{MAX_GRID, MAX_HEIGHT_MM, MIN_HEIGHT_MM};
use crate::naming::csv::WrongCell;
use crate::naming::words::Word as _;

/// The table of papers of the base library.
pub const PAPERS: &str = include_str!("../../../../library/base/papers.csv");

/// What a preset turned upright ends in.
pub const PORTRAIT: &str = " portrait";

crate::word_enum! {
    /// The papers that belong together.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
    pub enum Series {
        /// ISO 216. A sheet with a size of its own is printed on the smallest of these that holds it.
        #[default]
        IsoA,
        /// Letter, Legal and the sizes of ANSI Y14.1. A project on one of these has its upright reports on Letter.
        Us,
    }
}

/// A row of the table of papers.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PaperRow {
    /// `A4`.
    pub name: String,
    /// The long and the short side, in millimetres.
    pub long: f64,
    pub short: f64,
    /// The grid of a landscape sheet.
    pub columns: u32,
    pub rows: u32,
    pub series: Series,
    /// Another name it is typed by.
    pub also: String,
    /// Its name in the standard that every print system reads (PWG 5101.1).
    pub print_name: String,
    /// Its place in a list.
    pub order: Option<u16>,
}

/// A name of a paper: one or two words of letters and digits with a space between them, and not one that says which way up it is.
fn is_name(text: &str) -> bool {
    let word = |w: &str| !w.is_empty() && w.bytes().all(|b| b.is_ascii_alphanumeric());
    text.len() <= 32
        && text.split(' ').count() <= 2
        && text.split(' ').all(word)
        && !text.to_ascii_lowercase().ends_with("portrait")
        && !text.to_ascii_lowercase().ends_with("landscape")
}

impl PaperRow {
    /// Takes in the cell `text` of column `word`, a side in mm.
    ///
    /// # Errors
    /// It is not what the column has: what that is.
    pub fn set(&mut self, word: &str, text: &str) -> Result<(), WrongCell> {
        let side = || {
            let fits = |x: &f64| (f64::from(MIN_HEIGHT_MM)..=f64::from(MAX_HEIGHT_MM)).contains(&x.round());
            text.parse().ok().filter(fits).ok_or_else(|| WrongCell(format!("a side of {MIN_HEIGHT_MM} to {MAX_HEIGHT_MM} mm")))
        };
        let count = || text.parse().ok().filter(|n| (1..=MAX_GRID).contains(n)).ok_or_else(|| WrongCell(format!("a whole number, 1 to {MAX_GRID}")));
        let name = || {
            if is_name(text) { Ok(text.to_string()) } else { Err(WrongCell("one or two words of letters and digits, such as A4 or ANSI C".into())) }
        };
        match word {
            "name" => self.name = name()?,
            "long" => self.long = side()?,
            "short" => self.short = side()?,
            "columns" => self.columns = count()?,
            "rows" => self.rows = count()?,
            "series" => self.series = Series::parse(text).ok_or_else(|| WrongCell(format!("one of {}", Series::WORDS.join(", "))))?,
            "also" => self.also = name()?,
            "print_name" => self.print_name = text.to_string(),
            "order" => self.order = Some(text.parse().map_err(|_| "a whole number")?),
            _ => {}
        }
        Ok(())
    }

    /// What is missing for it to be a paper, or does not go together.
    pub fn problem(&self) -> Option<&'static str> {
        let grid = self.columns > 0 && self.rows > 0;
        match self {
            _ if self.name.is_empty() => Some("there is no name"),
            _ if self.long <= 0.0 || self.short <= 0.0 => Some("it needs a long and a short side"),
            _ if self.long < self.short => Some("its long side is shorter than its short side"),
            _ if !grid => Some("it needs columns and rows"),
            _ if self.print_name.is_empty() => Some("there is no print_name, which a printer knows it by"),
            _ => None,
        }
    }
}

/// A sheet of a paper of the table, one way up.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Preset {
    /// `A4`, `A4 portrait`.
    pub name: String,
    /// In whole millimetres.
    pub width: u32,
    pub height: u32,
    pub columns: u32,
    pub rows: u32,
    /// Which paper it is, by its place in [`papers`].
    paper: usize,
}

impl Preset {
    /// The paper it is.
    pub fn paper(&self) -> Option<&'static PaperRow> {
        papers().get(self.paper)
    }
}

/// The papers, in their order. One whose row is damaged is left out (not reachable in a tested build).
pub fn papers() -> &'static [PaperRow] {
    static ROWS: OnceLock<Vec<PaperRow>> = OnceLock::new();
    ROWS.get_or_init(|| load(PAPERS))
}

/// Reads the papers of the table `text`, in their order.
pub fn load(text: &str) -> Vec<PaperRow> {
    let read = |cells: Vec<(String, String)>| {
        let mut row = PaperRow::default();
        for (word, cell) in &cells {
            // A cell that is not what it should be leaves the row without it.
            let _ = row.set(word, cell);
        }
        row
    };
    let mut rows: Vec<PaperRow> = crate::naming::csv::own_table(text).into_iter().map(read).filter(|r| r.problem().is_none()).collect();
    rows.sort_by_key(|r| r.order.unwrap_or(u16::MAX));
    rows
}

/// The sheets there is a name for, each paper landscape and then portrait.
pub fn presets() -> &'static [Preset] {
    static SHEETS: OnceLock<Vec<Preset>> = OnceLock::new();
    SHEETS.get_or_init(|| {
        let both = |(paper, p): (usize, &PaperRow)| {
            // The sides were read as sizes of a sheet.
            let (long, short) = (p.long.round() as u32, p.short.round() as u32);
            let landscape = Preset { name: p.name.clone(), width: long, height: short, columns: p.columns, rows: p.rows, paper };
            let portrait = Preset { name: format!("{}{PORTRAIT}", p.name), width: short, height: long, columns: p.rows, rows: p.columns, paper };
            [landscape, portrait]
        };
        papers().iter().enumerate().flat_map(both).collect()
    })
}

/// The paper named `name`, or that is also called that, in any case.
pub fn named(name: &str) -> Option<&'static PaperRow> {
    papers().iter().find(|p| p.name.eq_ignore_ascii_case(name) || (!name.is_empty() && p.also.eq_ignore_ascii_case(name)))
}
