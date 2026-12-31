//! A list as a spreadsheet has it: headings, and rows of text and numbers.

/// A cell.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Text(String),
    /// A number and its unit; no unit is empty.
    Number(f64, &'static str),
}

/// A list.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Sheet {
    pub name: String,
    pub headings: Vec<String>,
    pub rows: Vec<Vec<Value>>,
}
