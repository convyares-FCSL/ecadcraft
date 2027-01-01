//! The bytes of a list as rows of text cells: `.csv` with a comma, a semicolon or a tab, in UTF-8, UTF-16 or
//! Windows-1252, and `.xlsx`.
//!
//! Pure: bytes in, cells out. Bounded by [`MAX_BYTES`], [`MAX_ROWS`], [`MAX_COLUMNS`], [`MAX_CELL`] and [`MAX_UNPACKED`].

use std::io::Cursor;

use calamine::{DataRef, Reader, Xlsx};
use ecad_model::naming::csv::records;

use crate::CmdError;
use crate::plc::tagtable::{MAX_FIELDS, unneutral};

/// Largest file read (8 MB).
pub(crate) const MAX_BYTES: usize = 8 << 20;
/// Most rows read.
pub(crate) const MAX_ROWS: usize = 20_000;
/// Most columns read.
pub(crate) const MAX_COLUMNS: usize = 64;
/// Longest cell kept. A longer one is cut just past this, longer than any field takes, so its field refuses it.
pub(crate) const MAX_CELL: usize = 1_000;
/// Most an `.xlsx` may say it unpacks to (256 MB).
const MAX_UNPACKED: u64 = 256 << 20;

/// A row that has something in it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct Row {
    /// Its number as a spreadsheet shows it.
    pub(crate) number: u32,
    pub(crate) cells: Vec<String>,
}

impl Row {
    /// Cell `i`, trimmed; empty when there is none, or it says that its column does not apply to the row, as a list
    /// writes it: with a `'` before it in a `.csv`.
    pub(crate) fn cell(&self, i: usize) -> &str {
        self.cells.get(i).map(|c| c.trim()).filter(|c| c.trim_start_matches('\'') != ecad_model::objects::report::NOT_APPLICABLE).unwrap_or_default()
    }
}

/// One sheet of a list.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct Sheet {
    /// The file's sheets, in order; none in a `.csv`.
    pub(crate) names: Vec<String>,
    /// The sheet read.
    pub(crate) name: Option<String>,
    pub(crate) rows: Vec<Row>,
    /// Its cells are apart by something other than a comma, so a comma in a number is a decimal comma.
    pub(crate) comma_is_decimal: bool,
}

/// Read `bytes`: an `.xlsx`'s sheet named `sheet` (absent: the first with something in it), or a `.csv`.
///
/// # Errors
/// Too large, too many rows, no such sheet, or a file that is neither; in words.
pub(crate) fn read(bytes: &[u8], sheet: Option<&str>) -> Result<Sheet, CmdError> {
    if bytes.len() > MAX_BYTES {
        return Err(CmdError::refused(format!("The list is larger than {} MB, the most that is read.", MAX_BYTES >> 20)));
    }
    let read = if bytes.starts_with(b"PK\x03\x04") {
        xlsx(bytes, sheet)?
    } else if bytes.starts_with(&[0xD0, 0xCF, 0x11, 0xE0]) {
        return Err(CmdError::refused("This is an older Excel file (.xls), or one with a password. Save it as .xlsx or .csv, with no password."));
    } else {
        csv(&text_of(bytes)?)?
    };
    if read.rows.is_empty() {
        return Err(CmdError::refused("The list has nothing in it."));
    }
    Ok(read)
}

fn too_many_rows() -> CmdError {
    CmdError::refused(format!("The list has more than {MAX_ROWS} rows, the most that are read. Split it in two."))
}

fn clipped(s: &str) -> String {
    s.chars().take(MAX_CELL + 1).collect()
}

// ---------------------------------------------------------------- .csv

/// The characters Windows-1252 has at 0x80–0x9F; the rest are Latin-1's.
const WINDOWS_1252: [char; 32] = [
    '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8d}', 'Ž', '\u{8f}', '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜',
    '™', 'š', '›', 'œ', '\u{9d}', 'ž', 'Ÿ',
];

fn text_of(bytes: &[u8]) -> Result<String, CmdError> {
    let utf16 = |b: &[u8], unit: fn([u8; 2]) -> u16| {
        let units = b.as_chunks::<2>().0.iter().copied().map(unit);
        char::decode_utf16(units).map(|c| c.unwrap_or(char::REPLACEMENT_CHARACTER)).collect::<String>()
    };
    let text = if let Some(b) = bytes.strip_prefix(&[0xFF, 0xFE]) {
        utf16(b, u16::from_le_bytes)
    } else if let Some(b) = bytes.strip_prefix(&[0xFE, 0xFF]) {
        utf16(b, u16::from_be_bytes)
    } else {
        let b = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
        match std::str::from_utf8(b) {
            Ok(t) => t.to_string(),
            Err(_) => b
                .iter()
                .map(|c| match c {
                    0x80..=0x9F => WINDOWS_1252.get(usize::from(c - 0x80)).copied().unwrap_or(char::REPLACEMENT_CHARACTER),
                    _ => char::from(*c),
                })
                .collect(),
        }
    };
    if text.contains('\0') {
        return Err(CmdError::refused("This is not a list ECAD reads: give a .csv or an .xlsx."));
    }
    Ok(text)
}

/// What separates the cells: the separator that gives the most of the first rows the same number of cells.
fn separator(text: &str) -> char {
    let score = |sep: char| {
        let mut widths = std::collections::BTreeMap::new();
        for (cells, _) in records(text, sep).at_most(MAX_FIELDS).take(20) {
            if cells.len() > 1 {
                *widths.entry(cells.len()).or_insert(0usize) += 1;
            }
        }
        widths.into_iter().map(|(cells, rows)| rows * (cells - 1)).max().unwrap_or(0)
    };
    // The last of equals: a semicolon list may hold as many decimal commas.
    [',', '\t', ';'].into_iter().max_by_key(|s| score(*s)).unwrap_or(',')
}

fn csv(text: &str) -> Result<Sheet, CmdError> {
    let sep = separator(text);
    let mut rows = Vec::new();
    for (i, (cells, closed)) in records(text, sep).at_most(MAX_FIELDS).enumerate() {
        let number = u32::try_from(i).unwrap_or(u32::MAX).saturating_add(1);
        if !closed {
            return Err(CmdError::refused(format!("Row {number} has a quotation mark that is never closed. Close it, or take it out.")));
        }
        if cells.iter().all(|c| c.trim().is_empty()) {
            continue;
        }
        if rows.len() == MAX_ROWS {
            return Err(too_many_rows());
        }
        rows.push(Row { number, cells: cells.iter().map(|c| clipped(unneutral(c))).collect() });
    }
    Ok(Sheet { rows, comma_is_decimal: sep != ',', ..Sheet::default() })
}

// ---------------------------------------------------------------- .xlsx

/// What the files in the `.xlsx` say they unpack to, together, from the directory at its end; `None` when it has none.
fn unpacked(bytes: &[u8]) -> Option<u64> {
    let u32_at = |i: usize| bytes.get(i..i.checked_add(4)?).and_then(|b| b.try_into().ok()).map(u32::from_le_bytes);
    let u16_at = |i: usize| bytes.get(i..i.checked_add(2)?).and_then(|b| b.try_into().ok()).map(u16::from_le_bytes).map(usize::from);
    let end = bytes.windows(4).rposition(|w| w == b"PK\x05\x06")?;
    let files = u16_at(end.checked_add(10)?)?;
    let mut at = usize::try_from(u32_at(end.checked_add(16)?)?).ok()?;
    let mut sum = 0u64;
    for _ in 0..files {
        if bytes.get(at..at.checked_add(4)?)? != b"PK\x01\x02" {
            return None;
        }
        sum = sum.saturating_add(u64::from(u32_at(at + 24)?));
        at = at.checked_add(46 + u16_at(at + 28)? + u16_at(at + 30)? + u16_at(at + 32)?)?;
    }
    Some(sum)
}

fn xlsx(bytes: &[u8], sheet: Option<&str>) -> Result<Sheet, CmdError> {
    let broken = || CmdError::refused("This Excel file could not be read. Open it in Excel and save it again as .xlsx, or as .csv.");
    if unpacked(bytes).ok_or_else(broken)? > MAX_UNPACKED {
        return Err(CmdError::refused("This Excel file unpacks to more than ECAD reads. Save the sheet with the list as .csv."));
    }
    let mut book: Xlsx<_> = Xlsx::new(Cursor::new(bytes)).map_err(|_| broken())?;
    let names: Vec<String> = book.sheet_names();
    let read = |book: &mut Xlsx<Cursor<&[u8]>>, name: &str| -> Result<Vec<Row>, CmdError> {
        let mut cells = book.worksheet_cells_reader(name).map_err(|_| broken())?;
        let mut rows: Vec<Row> = Vec::new();
        while let Some(cell) = cells.next_cell().map_err(|_| broken())? {
            let (r, c) = cell.get_position();
            let (Some(text), Ok(c)) = (shown(cell.get_value()), usize::try_from(c)) else { continue };
            if c >= MAX_COLUMNS {
                continue;
            }
            let number = r.saturating_add(1);
            if rows.last().is_none_or(|l| l.number != number) {
                if rows.len() == MAX_ROWS {
                    return Err(too_many_rows());
                }
                rows.push(Row { number, cells: Vec::new() });
            }
            if let Some(row) = rows.last_mut() {
                if row.cells.len() <= c {
                    row.cells.resize(c + 1, String::new());
                }
                if let Some(at) = row.cells.get_mut(c) {
                    *at = text;
                }
            }
        }
        Ok(rows)
    };
    if let Some(want) = sheet {
        let name = names.iter().find(|n| n.trim().eq_ignore_ascii_case(want.trim())).cloned().ok_or_else(|| {
            CmdError::refused(format!("The file has no sheet \"{}\"; it has: {}.", ecad_model::naming::text::clip(want, 32), names.join(", ")))
        })?;
        let rows = read(&mut book, &name)?;
        return Ok(Sheet { rows, names, name: Some(name), comma_is_decimal: false });
    }
    for name in &names {
        // A chart has no cells to read: the next sheet is tried.
        if let Ok(rows) = read(&mut book, name)
            && !rows.is_empty()
        {
            return Ok(Sheet { rows, name: Some(name.clone()), names, comma_is_decimal: false });
        }
    }
    match names.first() {
        // The reason, when it is not that they are all empty.
        Some(first) => read(&mut book, first).map(|rows| Sheet { rows, ..Sheet::default() }),
        None => Err(broken()),
    }
}

/// A cell as a person reads it; `None` for an empty one.
fn shown(v: &DataRef<'_>) -> Option<String> {
    let text = match v {
        DataRef::Empty => return None,
        DataRef::String(s) => clipped(s),
        DataRef::SharedString(s) => clipped(s),
        // Excel keeps every number as this: 3 is 3, and 0.1 + 0.2 is 0.3.
        DataRef::Float(n) if n.abs() < 1e6 => format!("{}", (n * 1e9).round() / 1e9),
        DataRef::Float(n) => n.to_string(),
        DataRef::Int(n) => n.to_string(),
        DataRef::Bool(b) => ecad_model::naming::words::flag_word(*b).to_string(),
        DataRef::DateTime(d) => d.to_string(),
        DataRef::DateTimeIso(s) | DataRef::DurationIso(s) => clipped(s),
        DataRef::Error(e) => e.to_string(),
    };
    (!text.trim().is_empty()).then_some(text)
}
