//! Lists written as an Excel workbook (`.xlsx`), one sheet a list.
//!
//! # Semantics
//! - A sheet's first row is its headings, frozen and with a filter on every column.
//! - A number is a number, its unit in the heading (`Length (m)`); one whose unit is not its column's keeps its unit and
//!   is text.
//! - Text is text, whatever it starts with: `-K01` stays as typed and nothing is read as a formula.
//! - The same sheets give the same bytes.
//!
//! Excludes: reading (`file`), and which rows and columns a list has.

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::io::{Cursor, Write as _};

use zip::write::SimpleFileOptions;

use crate::error::CmdError;

/// The most Excel takes: rows of a sheet, characters of a cell, characters of a sheet's name.
const MAX_ROWS: usize = 1_048_576;
const MAX_CELL: usize = 32_767;
const MAX_NAME: usize = 31;
/// The narrowest and widest a column starts, in characters.
const WIDTH: (usize, usize) = (8, 60);

const HEAD: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n";
const MAIN: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
const RELATIONS: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const PACKAGE: &str = "http://schemas.openxmlformats.org/package/2006";
/// The cell formats of [`styles`]: a heading, and text that stays text when it is edited.
const HEADING: usize = 1;
const TEXT: usize = 2;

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

/// The workbook of `sheets`, in their order.
///
/// # Errors
/// A list with more rows than a sheet takes.
pub fn write(sheets: &[Sheet]) -> Result<Vec<u8>, CmdError> {
    if let Some(s) = sheets.iter().find(|s| s.rows.len() >= MAX_ROWS) {
        return Err(CmdError::refused(format!("{} has more rows than an Excel sheet takes ({MAX_ROWS}). Export it as CSV.", s.name)));
    }
    let names = names(sheets);
    let mut files = vec![
        ("[Content_Types].xml".to_string(), content_types(sheets.len())),
        ("_rels/.rels".to_string(), relations(&[(format!("{RELATIONS}/officeDocument"), "xl/workbook.xml".to_string())])),
        ("xl/workbook.xml".to_string(), workbook(sheets, &names)),
    ];
    let mut parts: Vec<_> = (1..=sheets.len()).map(|n| (format!("{RELATIONS}/worksheet"), format!("worksheets/sheet{n}.xml"))).collect();
    parts.push((format!("{RELATIONS}/styles"), "styles.xml".to_string()));
    files.push(("xl/_rels/workbook.xml.rels".to_string(), relations(&parts)));
    files.push(("xl/styles.xml".to_string(), styles()));
    files.extend((1..).zip(sheets).map(|(n, s)| (format!("xl/worksheets/sheet{n}.xml"), sheet(s))));
    zipped(&files).map_err(|e| CmdError::refused(format!("The Excel file could not be made: {e}.")))
}

/// A `.zip` of `files`, each a name and what is in it. The same files give the same bytes.
///
/// # Errors
/// A file larger than the format takes.
pub fn zipped<T: AsRef<[u8]>>(files: &[(String, T)]) -> std::io::Result<Vec<u8>> {
    // No clock: the entries carry the format's first date.
    let how = SimpleFileOptions::default().last_modified_time(zip::DateTime::default());
    let mut z = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, held) in files {
        z.start_file(name.as_str(), how)?;
        z.write_all(held.as_ref())?;
    }
    Ok(z.finish()?.into_inner())
}

/// The sheets' names as Excel takes them: none of `[]:*?/\`, no `'` at an end, at most [`MAX_NAME`] characters, and no two
/// the same.
fn names(sheets: &[Sheet]) -> Vec<String> {
    let mut used = BTreeSet::new();
    let mut out = Vec::new();
    for s in sheets {
        let plain: String = s.name.chars().map(|c| if c.is_control() || "[]:*?/\\".contains(c) { ' ' } else { c }).collect();
        let plain = plain.trim_matches([' ', '\'']);
        let plain = if plain.is_empty() { "List" } else { plain };
        let cut = |n: usize| plain.chars().take(n).collect::<String>();
        let mut name = cut(MAX_NAME);
        let mut n = 2;
        while !used.insert(name.to_lowercase()) {
            let end = format!(" {n}");
            name = cut(MAX_NAME - end.len()) + &end;
            n += 1;
        }
        out.push(name);
    }
    out
}

fn content_types(sheets: usize) -> String {
    const SHEETML: &str = "application/vnd.openxmlformats-officedocument.spreadsheetml";
    let mut out = format!(
        "{HEAD}<Types xmlns=\"{PACKAGE}/content-types\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"xml\" ContentType=\"application/xml\"/>"
    );
    let mut part = |name: &str, kind: &str| _ = write!(out, "<Override PartName=\"/xl/{name}.xml\" ContentType=\"{SHEETML}.{kind}+xml\"/>");
    part("workbook", "sheet.main");
    part("styles", "styles");
    for n in 1..=sheets {
        part(&format!("worksheets/sheet{n}"), "worksheet");
    }
    out + "</Types>"
}

fn relations(parts: &[(String, String)]) -> String {
    let mut out = format!("{HEAD}<Relationships xmlns=\"{PACKAGE}/relationships\">");
    for (n, (kind, target)) in (1..).zip(parts) {
        let _ = write!(out, "<Relationship Id=\"rId{n}\" Type=\"{kind}\" Target=\"{target}\"/>");
    }
    out + "</Relationships>"
}

fn workbook(sheets: &[Sheet], names: &[String]) -> String {
    let mut out = format!("{HEAD}<workbook xmlns=\"{MAIN}\" xmlns:r=\"{RELATIONS}\"><sheets>");
    for (n, name) in (1..).zip(names) {
        let _ = write!(out, "<sheet name=\"{}\" sheetId=\"{n}\" r:id=\"rId{n}\"/>", escaped(name));
    }
    out.push_str("</sheets><definedNames>");
    // What a filter covers is also a hidden name, as Excel writes it.
    for (i, (s, name)) in sheets.iter().zip(names).enumerate() {
        if let Some((last, rows)) = extent(s) {
            let quoted = escaped(&name.replace('\'', "''"));
            let _ = write!(
                out,
                "<definedName name=\"_xlnm._FilterDatabase\" localSheetId=\"{i}\" hidden=\"1\">'{quoted}'!$A$1:${last}${rows}</definedName>"
            );
        }
    }
    out + "</definedNames></workbook>"
}

fn styles() -> String {
    format!(
        "{HEAD}<styleSheet xmlns=\"{MAIN}\"><fonts count=\"2\"><font><sz val=\"11\"/><name val=\"Calibri\"/></font><font><b/><sz val=\"11\"/><name val=\"Calibri\"/></font></fonts><fills count=\"2\"><fill><patternFill patternType=\"none\"/></fill><fill><patternFill patternType=\"gray125\"/></fill></fills><borders count=\"1\"><border><left/><right/><top/><bottom/><diagonal/></border></borders><cellStyleXfs count=\"1\"><xf numFmtId=\"0\" fontId=\"0\" fillId=\"0\" borderId=\"0\"/></cellStyleXfs><cellXfs count=\"3\"><xf numFmtId=\"0\" fontId=\"0\" fillId=\"0\" borderId=\"0\" xfId=\"0\"/><xf numFmtId=\"49\" fontId=\"1\" fillId=\"0\" borderId=\"0\" xfId=\"0\" applyNumberFormat=\"1\" applyFont=\"1\"/><xf numFmtId=\"49\" fontId=\"0\" fillId=\"0\" borderId=\"0\" xfId=\"0\" applyNumberFormat=\"1\"/></cellXfs><cellStyles count=\"1\"><cellStyle name=\"Normal\" xfId=\"0\" builtinId=\"0\"/></cellStyles></styleSheet>"
    )
}

/// The last column's letters and the last row of what `s` fills; none for a list with no columns.
fn extent(s: &Sheet) -> Option<(String, usize)> {
    Some((letters(s.headings.len().checked_sub(1)?), s.rows.len() + 1))
}

/// The letters of column `i`: `A`, `Z`, `AA`.
fn letters(mut i: usize) -> String {
    let mut out = String::new();
    loop {
        out.insert(0, char::from(b'A' + u8::try_from(i % 26).unwrap_or_default()));
        match (i / 26).checked_sub(1) {
            Some(next) => i = next,
            None => return out,
        }
    }
}

fn sheet(s: &Sheet) -> String {
    // A column's unit is its first number's.
    let unit = |i: usize| s.rows.iter().find_map(|r| if let Some(Value::Number(_, u)) = r.get(i) { Some(*u) } else { None }).unwrap_or_default();
    let units: Vec<&str> = (0..s.headings.len()).map(unit).collect();
    let titles: Vec<String> = s
        .headings
        .iter()
        .zip(&units)
        .map(|(h, u)| if u.is_empty() || h.ends_with(&format!("({u})")) { h.clone() } else { format!("{h} ({u})") })
        .collect();
    let mut widths: Vec<usize> = titles.iter().map(|t| t.chars().count() + 3).collect();
    let mut data = String::from("<sheetData><row r=\"1\">");
    for (i, t) in titles.iter().enumerate() {
        text(&mut data, &letters(i), 1, HEADING, t);
    }
    data.push_str("</row>");
    let columns: Vec<String> = (0..titles.len()).map(letters).collect();
    for (r, row) in (2..).zip(&s.rows) {
        let _ = write!(data, "<row r=\"{r}\">");
        for (((v, unit), column), width) in row.iter().zip(&units).zip(&columns).zip(&mut widths) {
            let long = match v {
                Value::Number(n, u) if u == unit && n.is_finite() => {
                    let n = n.to_string();
                    let _ = write!(data, "<c r=\"{column}{r}\"><v>{n}</v></c>");
                    n.len()
                }
                Value::Number(n, u) => {
                    let t = format!("{n} {u}");
                    text(&mut data, column, r, TEXT, t.trim_end());
                    t.chars().count()
                }
                Value::Text(t) => {
                    text(&mut data, column, r, TEXT, t);
                    t.lines().map(|l| l.chars().count()).max().unwrap_or_default()
                }
            };
            *width = (*width).max(long + 1);
        }
        data.push_str("</row>");
    }
    let mut out = format!(
        "{HEAD}<worksheet xmlns=\"{MAIN}\"><sheetViews><sheetView workbookViewId=\"0\"><pane ySplit=\"1\" topLeftCell=\"A2\" activePane=\"bottomLeft\" state=\"frozen\"/></sheetView></sheetViews>"
    );
    if !widths.is_empty() {
        out.push_str("<cols>");
        for (n, w) in (1..).zip(&widths) {
            let _ = write!(out, "<col min=\"{n}\" max=\"{n}\" width=\"{}\" customWidth=\"1\"/>", w.clamp(&WIDTH.0, &WIDTH.1));
        }
        out.push_str("</cols>");
    }
    out.push_str(&data);
    out.push_str("</sheetData>");
    if let Some((last, rows)) = extent(s) {
        let _ = write!(out, "<autoFilter ref=\"A1:{last}{rows}\"/>");
    }
    out + "</worksheet>"
}

/// A cell of text; an empty one is left out.
fn text(out: &mut String, column: &str, row: usize, style: usize, t: &str) {
    if !t.is_empty() {
        let cut: String = t.chars().take(MAX_CELL).collect();
        let _ = write!(out, "<c r=\"{column}{row}\" s=\"{style}\" t=\"inlineStr\"><is><t xml:space=\"preserve\">{}</t></is></c>", escaped(&cut));
    }
}

/// `t` as XML text: its marks as entities, a character XML does not take left out, and a `_x000D_` kept from being read
/// as the character it codes.
fn escaped(t: &str) -> String {
    let mut out = String::with_capacity(t.len());
    for (i, c) in t.char_indices() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '_' if coded(t.get(i..).unwrap_or_default()) => out.push_str("_x005F_"),
            '\t' | '\n' => out.push(c),
            '\r' | '\u{fffe}' | '\u{ffff}' => {}
            c if c < ' ' => {}
            c => out.push(c),
        }
    }
    out
}

/// Whether `t` starts with a coded character (`_x000D_`).
fn coded(t: &str) -> bool {
    matches!(t.as_bytes(), [b'_', b'x', a, b, c, d, b'_', ..] if [a, b, c, d].iter().all(|h| h.is_ascii_hexdigit()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_workbook_reads_back_as_it_was_written() {
        use calamine::{Data, Reader as _};
        let t = |s: &str| Value::Text(s.into());
        let one = Sheet {
            name: "Wires / cores".into(),
            headings: vec!["Tag".into(), "Length".into(), "Note".into()],
            rows: vec![
                vec![t("-K01"), Value::Number(2.5, "m"), t("=1+1")],
                vec![t("0012"), Value::Number(30.0, "mm"), t("a & b <c> \"d\" _x000D_\u{1}")],
                vec![t(""), t("?"), t("  two\nlines ")],
            ],
        };
        let two = Sheet { name: "wires   cores".into(), ..Sheet::default() };
        let bytes = write(&[one.clone(), two.clone()]).unwrap();
        assert_eq!(bytes, write(&[one, two]).unwrap());
        let mut book: calamine::Xlsx<_> = calamine::open_workbook_from_rs(Cursor::new(bytes)).unwrap();
        assert_eq!(book.sheet_names(), ["Wires   cores", "wires   cores 2"]);
        let sheet = book.worksheet_range("Wires   cores").unwrap();
        let s = |s: &str| Data::String(s.into());
        let rows: Vec<Vec<Data>> = sheet.rows().map(<[Data]>::to_vec).collect();
        assert_eq!(rows[0], [s("Tag"), s("Length (m)"), s("Note")]);
        assert_eq!(rows[1], [s("-K01"), Data::Float(2.5), s("=1+1")]);
        assert_eq!(rows[2][..2], [s("0012"), s("30 mm")]);
        assert_eq!(rows[3], [Data::Empty, s("?"), s("  two\nlines ")]);
        assert!(book.worksheet_formula("Wires   cores").unwrap().is_empty());
        assert_eq!(escaped("a & b _x000D_\u{1}"), "a &amp; b _x005F_x000D_");
    }

    #[test]
    fn columns_count_in_letters() {
        assert_eq!([0, 25, 26, 701, 702].map(letters), ["A", "Z", "AA", "ZZ", "AAA"]);
    }
}
