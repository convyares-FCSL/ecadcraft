//! A CSV file read into rows of one type.
//!
//! # Semantics
//! - The first row is the head: the stored words of the fields, each figure with its unit in brackets. Commas stand between cells, or
//!   semicolons or tabs when the head has those. A comma in a number is a decimal comma only where no comma stands between cells.
//! - A column that can't be read leaves its values blank, and so does a cell. The rest of the row is read.
//! - Rows are numbered as a spreadsheet does it: the head is 1, and a blank line counts.
//!
//! What a column means is said by the type of the row ([`Record`], in `records.rs`).

use std::sync::Arc;

use ecad_model::Language;
use ecad_model::naming::words::Word;

use crate::contents::{Cells, Placed, Written};
use crate::findings::{Findings, Place, Weight};
use crate::rules::clip;
use crate::units::{self, Quantity, Unit};

/// The most rows of one file.
pub const MAX_ROWS: usize = 200_000;

/// What is wrong with a value, and what to write.
#[derive(Debug, PartialEq)]
pub(crate) struct Wrong(pub(crate) String, pub(crate) String);

impl Wrong {
    pub(crate) fn new<T>(what: impl Into<String>, write: impl Into<String>) -> Result<T, Wrong> {
        Err(Wrong(what.into(), write.into()))
    }
}

/// What stands in a column.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Is {
    /// Words or a count, as written.
    Words,
    /// A figure, handed on in this unit.
    Figure(&'static str),
    /// A rating, which its device type reads, with the quantities it may be in; none for one without a unit.
    Rating(Vec<Quantity>),
}

/// A value on its way into a row.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Value<'a> {
    Words(&'a str),
    /// `x` in `unit`, to be kept in the field's `own`.
    Figure {
        x: f64,
        unit: &'static Unit,
        own: &'static Unit,
    },
    Rating {
        text: &'a str,
        head: Option<&'static Unit>,
        comma_is_decimal: bool,
    },
}

/// The type of a row.
pub(crate) trait Record: Default {
    /// The columns it has.
    const COLUMNS: &'static [&'static str];
    /// The column that may stand once more for each language, as `name.german`.
    const TRANSLATED: Option<&'static str> = None;
    /// Whether a column it does not know is passed over: what the file holds has no meaning yet.
    const OPEN: bool = false;

    /// What stands in column `word`; `None` when it has no such column.
    fn column(word: &str) -> Option<Is> {
        Self::COLUMNS.contains(&word).then_some(Is::Words)
    }

    /// Takes in one value that is not blank. Ratings come after the other columns.
    fn set(&mut self, word: &str, value: Value<'_>) -> Result<(), Wrong>;

    fn translate(&mut self, _: Language, _: &str) {}

    /// Where the cells that were read are kept as they were written; `None` where the whole file is kept. Figures and ratings put
    /// themselves there in [`Record::set`], as they know their units.
    fn written(&mut self) -> Option<&mut Cells>;

    /// Whether the row says what it is.
    fn named(&self) -> Result<(), Wrong>;
}

/// The records of a CSV text, each with whether its quotation marks are closed.
struct Records<'a> {
    rest: std::iter::Peekable<std::str::Chars<'a>>,
    between: char,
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

/// What stands between the cells: of the three, the one the head has most of.
fn between(text: &str) -> char {
    let head = text.lines().find(|l| !l.trim().is_empty()).unwrap_or_default();
    [';', '\t', ','].into_iter().max_by_key(|c| head.matches(*c).count()).unwrap_or(',')
}

/// `text`, a number with or without a unit of the kind of `head`.
pub(crate) fn measured(text: &str, head: &'static Unit, comma_is_decimal: bool) -> Result<(f64, &'static Unit), Wrong> {
    let mut text = text.trim().to_string();
    if text.contains(',') {
        if !comma_is_decimal {
            return Wrong::new(format!("`{}` may be a thousand or a decimal", clip(&text)), "Write it with a point, or with nothing for a thousand");
        }
        if text.matches(',').count() > 1 || text.contains('.') {
            return Wrong::new(format!("`{}` has more than one mark in it", clip(&text)), "Write only the decimal comma");
        }
        text = text.replace(',', ".");
    }
    let end = text.char_indices().find(|(i, c)| !(c.is_ascii_digit() || *c == '.' || (*i == 0 && *c == '-'))).map_or(text.len(), |(i, _)| i);
    let (number, after) = text.split_at(end);
    let Some(x) = number.parse::<f64>().ok().filter(|x| x.is_finite()) else {
        return Wrong::new(format!("`{}` is not a number", clip(&text)), format!("Write a number, in {}", head.written));
    };
    if after.trim().is_empty() {
        return Ok((x, head));
    }
    match units::known(after) {
        Some(u) if u.of == head.of => Ok((x, u)),
        _ => {
            Wrong::new(format!("`{}` is not a unit this figure can have", clip(after.trim())), format!("Write one of {}", units::listed(&[head.of])))
        }
    }
}

/// A column that is read.
struct Column {
    /// From 0.
    at: usize,
    word: String,
    is: Is,
    unit: Option<&'static Unit>,
    language: Option<Language>,
}

/// The column the head cell `head` makes.
fn column<R: Record>(at: usize, head: &str) -> Result<Column, (Weight, Wrong)> {
    let (word, given) = match head.split_once(['(', '[']) {
        Some((word, rest)) => (word.trim(), Some(rest.trim_end_matches([')', ']', ' ']))),
        None => (head.trim(), None),
    };
    let out = |what: String, write: String| Err((Weight::LeftOut, Wrong(what, write)));
    let made = |is, unit, language| Ok(Column { at, word: word.to_string(), is, unit, language });
    let unit = given.and_then(units::known);
    if let Some((base, language)) = word.split_once('.')
        && R::TRANSLATED == Some(base)
    {
        return match Language::parse(language) {
            Some(l) => made(Is::Words, None, Some(l)),
            None => out(format!("`{}` is not a language", clip(language)), format!("Write one of {}", Language::WORDS.join(", "))),
        };
    }
    let Some(is) = R::column(word) else {
        if R::OPEN {
            return match (given, unit) {
                (Some(g), None) => out(format!("{}: `{}` is not a unit that is known", clip(word), clip(g)), "Write another unit".into()),
                _ => made(Is::Words, unit, None),
            };
        }
        let like = word.to_lowercase().replace([' ', '-'], "_");
        let write = if R::column(&like).is_some() { format!("Write {like}") } else { "Correct it, or leave it for people".into() };
        return Err((Weight::Note, Wrong(format!("`{}` is not a column that is known, and is not read", clip(word)), write)));
    };
    let of = match &is {
        Is::Words => Vec::new(),
        Is::Figure(own) => units::known(own).map(|u| u.of).into_iter().collect(),
        Is::Rating(of) => of.clone(),
    };
    let first = units::UNITS.iter().find(|u| of.contains(&u.of)).map_or("", |u| u.written);
    match (given, unit) {
        (None, _) if of.is_empty() => made(is, None, None),
        (Some(_), _) if of.is_empty() => out(format!("{word} takes no unit"), format!("Write {word}")),
        (None, _) => out(format!("{word} has no unit"), format!("Write {word} ({first})")),
        (Some(_), Some(u)) if of.contains(&u.of) => made(is, Some(u), None),
        (Some(g), _) => out(format!("`{}` is not a unit of {word}", clip(g)), format!("Write one of {}", units::listed(&of))),
    }
}

/// The rows of `text`, the file `file`; `count` goes up by each.
pub(crate) fn rows<R: Record>(file: &Arc<str>, text: &str, findings: &mut Findings, count: &mut usize) -> Vec<Placed<R>> {
    let between = between(text);
    let comma_is_decimal = between != ',';
    let numbered = |i: usize| u32::try_from(i).unwrap_or(u32::MAX).saturating_add(1);
    let mut records = Records { rest: text.chars().peekable(), between }.enumerate().map(|(i, r)| (numbered(i), r));
    let filled = |cells: &[String]| cells.iter().any(|c| !c.trim().is_empty());
    let Some((_, (head, _))) = records.find(|(_, (cells, _))| filled(cells)) else {
        findings.say(Weight::LeftOut, (file, Place::File), "there is nothing in it", "Write the names of its columns in the first row");
        return Vec::new();
    };
    let mut columns: Vec<Column> = Vec::new();
    for (i, cell) in head.iter().enumerate().filter(|(_, c)| !c.trim().is_empty()) {
        let at = (file, Place::Column(numbered(i)));
        match column::<R>(i, cell) {
            Ok(c) if columns.iter().any(|o| o.word == c.word) => {
                findings.say(Weight::LeftOut, at, format!("{} is there twice, and the first is read", c.word), "Take one out");
            }
            Ok(c) => columns.push(c),
            Err((weight, Wrong(what, write))) => findings.say(weight, at, what, write),
        }
    }
    // A rating is read by the device type of its row, which has to be there first.
    columns.sort_by_key(|c| matches!(c.is, Is::Rating(_)));
    let mut out = Vec::new();
    for (row, (cells, closed)) in records {
        let here = (file, Place::Row(row));
        if !closed {
            findings.say(Weight::LeftOut, here, "a quotation mark is never closed, and nothing after it is read", "Close it, or take it out");
            break;
        }
        if !filled(&cells) {
            continue;
        }
        if out.len() == MAX_ROWS {
            findings.say(Weight::LeftOut, here, format!("there are more than {MAX_ROWS} rows, and the rest is not read"), "Make two files of it");
            break;
        }
        *count += 1;
        if cells.get(head.len()..).is_some_and(filled) {
            let what = format!("it has {} cells, and the head has {}", cells.len(), head.len());
            findings.say(Weight::LeftOut, here, what, "Put quotation marks around a cell with a comma in it");
            continue;
        }
        let mut record = R::default();
        for c in &columns {
            let cell = cells.get(c.at).map(|c| c.trim()).unwrap_or_default();
            if cell.is_empty() {
                continue;
            }
            let done = match (c.language, &c.is, c.unit) {
                (Some(l), ..) => {
                    record.translate(l, cell);
                    Ok(())
                }
                (None, Is::Figure(own), Some(head)) => measured(cell, head, comma_is_decimal)
                    .and_then(|(x, unit)| record.set(&c.word, Value::Figure { x, unit, own: units::known(own).unwrap_or(unit) })),
                (None, Is::Rating(_), head) => record.set(&c.word, Value::Rating { text: cell, head, comma_is_decimal }),
                _ => record.set(&c.word, Value::Words(cell)),
            };
            if done.is_ok()
                && c.is == Is::Words
                && let Some(written) = record.written()
            {
                written.insert(c.word.clone(), Written { text: cell.to_string(), unit: None });
            }
            if let Err(Wrong(what, write)) = done {
                let place = Place::Cell { row, column: numbered(c.at) };
                findings.say(Weight::LeftOut, (file, place), format!("{}: {what}", c.word), write);
            }
        }
        match record.named() {
            Ok(()) => out.push(Placed { file: file.clone(), place: Place::Row(row), is: record }),
            Err(Wrong(what, write)) => findings.say(Weight::LeftOut, here, what, write),
        }
    }
    out
}
