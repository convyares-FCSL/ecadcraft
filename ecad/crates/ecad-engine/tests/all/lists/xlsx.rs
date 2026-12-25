//! A small `.xlsx`, written by hand: its files stored, not packed.

/// The sum a zip keeps of a file's bytes.
fn crc(bytes: &[u8]) -> u32 {
    !bytes.iter().fold(!0u32, |c, b| (0..8).fold(c ^ u32::from(*b), |c, _| if c & 1 == 1 { (c >> 1) ^ 0xEDB8_8320 } else { c >> 1 }))
}

/// A zip of `files`. `says`: what its directory says each unpacks to, when that is not the truth.
pub(crate) fn zip(files: &[(String, String)], says: Option<u32>) -> Vec<u8> {
    let (mut out, mut directory) = (Vec::new(), Vec::new());
    for (name, text) in files {
        let at = out.len() as u32;
        let of = |size: u32| {
            let mut h: Vec<u8> = vec![20, 0, 0, 0, 0, 0, 0, 0, 0x21, 0];
            h.extend(crc(text.as_bytes()).to_le_bytes());
            h.extend((text.len() as u32).to_le_bytes());
            h.extend(size.to_le_bytes());
            h.extend((name.len() as u16).to_le_bytes());
            h.extend([0, 0]);
            h
        };
        let (local, central) = (of(text.len() as u32), of(says.unwrap_or(text.len() as u32)));
        out.extend(b"PK\x03\x04");
        out.extend(local);
        out.extend(name.as_bytes());
        out.extend(text.as_bytes());
        directory.extend(b"PK\x01\x02\x14\x00");
        directory.extend(central);
        directory.extend([0; 10]);
        directory.extend(at.to_le_bytes());
        directory.extend(name.as_bytes());
    }
    let (n, at, size) = (files.len() as u16, out.len() as u32, directory.len() as u32);
    out.extend(directory);
    out.extend(b"PK\x05\x06\0\0\0\0");
    out.extend(n.to_le_bytes());
    out.extend(n.to_le_bytes());
    out.extend(size.to_le_bytes());
    out.extend(at.to_le_bytes());
    out.extend([0, 0]);
    out
}

/// A cell: a number as Excel keeps one, else text.
fn cell(column: usize, row: usize, text: &str) -> String {
    let at = format!("{}{row}", char::from(b'A' + column as u8));
    match text.parse::<f64>() {
        _ if text.is_empty() => String::new(),
        Ok(n) => format!(r#"<c r="{at}"><v>{n}</v></c>"#),
        Err(_) => format!(r#"<c r="{at}" t="inlineStr"><is><t>{text}</t></is></c>"#),
    }
}

/// The files of a book with `sheets`, each a name and its rows.
pub(crate) fn files(sheets: &[(&str, &[&[&str]])]) -> Vec<(String, String)> {
    const MAIN: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
    const REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
    const PACKAGE: &str = "http://schemas.openxmlformats.org/package/2006/relationships";
    let (mut names, mut links, mut out) = (String::new(), String::new(), Vec::new());
    for (i, (name, rows)) in sheets.iter().enumerate() {
        let n = i + 1;
        names += &format!(r#"<sheet name="{name}" sheetId="{n}" r:id="rId{n}"/>"#);
        links += &format!(r#"<Relationship Id="rId{n}" Type="{REL}/worksheet" Target="worksheets/sheet{n}.xml"/>"#);
        let mut data = String::new();
        for (r, cells) in rows.iter().enumerate() {
            let row: String = cells.iter().enumerate().map(|(c, t)| cell(c, r + 1, t)).collect();
            data += &format!(r#"<row r="{}">{row}</row>"#, r + 1);
        }
        out.push((format!("xl/worksheets/sheet{n}.xml"), format!(r#"<worksheet xmlns="{MAIN}"><sheetData>{data}</sheetData></worksheet>"#)));
    }
    out.push(("xl/workbook.xml".into(), format!(r#"<workbook xmlns="{MAIN}" xmlns:r="{REL}"><sheets>{names}</sheets></workbook>"#)));
    let book = format!(r#"<Relationship Id="rId1" Type="{REL}/officeDocument" Target="xl/workbook.xml"/>"#);
    out.push(("_rels/.rels".into(), format!(r#"<Relationships xmlns="{PACKAGE}">{book}</Relationships>"#)));
    out.push(("xl/_rels/workbook.xml.rels".into(), format!(r#"<Relationships xmlns="{PACKAGE}">{links}</Relationships>"#)));
    out
}

/// A book with `sheets`.
pub(crate) fn book(sheets: &[(&str, &[&[&str]])]) -> Vec<u8> {
    zip(&files(sheets), None)
}
