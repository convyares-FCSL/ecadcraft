//! The text of a CSV file as rows of cells: where a cell ends, and what stands between two of them.
//!
//! # Semantics
//! - A cell with a comma, a quotation mark or a new line in it stands between quotation marks, and a mark in it is written twice.
//! - [`own_table`] reads the tables of the program's own libraries that this crate computes with. Whether such a table is right is the
//!   library's checker's to say; here a cell is a word of the head and its text, and nothing is refused.
//!
//! Excluded: what a column means, its units, and what is wrong in a table anybody wrote (`ecad-library`).

/// A cell that is not what its column has: what that is, as the end of "Write …".
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("write {0}")]
pub struct WrongCell(pub String);

impl From<&str> for WrongCell {
    fn from(what: &str) -> Self {
        WrongCell(what.to_string())
    }
}

/// The records of a CSV text, each with whether its quotation marks are closed.
#[derive(Debug, Clone)]
pub struct Records<'a> {
    rest: std::iter::Peekable<std::str::Chars<'a>>,
    between: char,
}

/// The records of `text`, whose cells stand with `between` between them.
pub fn records(text: &str, between: char) -> Records<'_> {
    Records { rest: text.chars().peekable(), between }
}

impl Iterator for Records<'_> {
    type Item = (Vec<String>, bool);

    fn next(&mut self) -> Option<Self::Item> {
        self.rest.peek()?;
        let (mut cells, mut cell, mut quoted) = (Vec::new(), String::new(), false);
        while let Some(c) = self.rest.next() {
            match c {
                '"' if quoted && self.rest.peek() == Some(&'"') => {
                    self.rest.next();
                    cell.push('"');
                }
                '"' if quoted => quoted = false,
                _ if quoted => cell.push(c),
                '"' if cell.trim().is_empty() => {
                    cell.clear();
                    quoted = true;
                }
                '\r' | '\n' => {
                    if c == '\r' && self.rest.peek() == Some(&'\n') {
                        self.rest.next();
                    }
                    break;
                }
                _ if c == self.between => cells.push(std::mem::take(&mut cell)),
                _ => cell.push(c),
            }
        }
        cells.push(cell);
        Some((cells, !quoted))
    }
}

/// What stands between the cells: of a comma, a semicolon and a tab, the one the head has most of.
pub fn between(text: &str) -> char {
    let head = text.lines().find(|l| !l.trim().is_empty()).unwrap_or_default();
    [';', '\t', ','].into_iter().max_by_key(|c| head.matches(*c).count()).unwrap_or(',')
}

/// The rows of a table of the program's own, each as its filled cells by the word of their column, without the unit the head gives.
pub(crate) fn own_table(text: &str) -> Vec<Vec<(String, String)>> {
    let mut all = records(text, ',').map(|(cells, _)| cells);
    let head: Vec<String> = all.next().unwrap_or_default().iter().map(|h| h.split('(').next().unwrap_or_default().trim().to_string()).collect();
    let filled = |cells: Vec<String>| -> Vec<(String, String)> {
        head.iter().cloned().zip(cells.iter().map(|c| c.trim().to_string())).filter(|(_, c)| !c.is_empty()).collect()
    };
    all.map(filled).filter(|r| !r.is_empty()).collect()
}
