//! Device tags written into the sheet's DXF as text: SolidCraft's export draws the views' lines, and the plugin
//! adds each placed device's tag, centred in its outline, as a DXF `TEXT` on a layer of its own ([`LAYER`]), so
//! any DXF reader shows it and can search it.
//!
//! # Semantics
//! - [`tag_in`] centres a tag in its outline at a height a person reads on the printed sheet: as high as fits
//!   the outline, at most [`MAX_HEIGHT_MM`] and never below [`MIN_HEIGHT_MM`] (a tag in a very small outline runs
//!   past it rather than shrink out of reach).
//! - [`add`] adds the layer to the DXF's layer table and one `TEXT` per tag to its entities, each with a handle
//!   of its own from the header's `$HANDSEED`, which it moves on past them; everything SolidCraft wrote stays
//!   as it was. Characters outside ASCII are written as `\U+XXXX`, as the DXF's code page needs.
//!
//! Excludes: the views' lines, the sheet's border and every other entity, which are SolidCraft's.

use crate::Error;

/// The layer the tags are on: ECAD hides it when it places the drawing, as it draws the tags from the map.
pub const LAYER: &str = "ECAD-TAGS";
/// Highest tag, in sheet millimetres.
pub const MAX_HEIGHT_MM: f64 = 3.5;
/// Lowest tag, in sheet millimetres: the smallest text ISO 3098 prints.
pub const MIN_HEIGHT_MM: f64 = 1.8;
/// A character's width as a share of its height, for fitting a tag across its outline.
const WIDTH_PER_HEIGHT: f64 = 0.7;
/// Share of the outline's width and height a tag may take.
const FILL: f64 = 0.8;

/// One tag to write: its text, its centre on the sheet and its height, in sheet millimetres.
#[derive(Debug, Clone, PartialEq)]
pub struct Tag {
    pub text: String,
    pub at: [f64; 2],
    pub height: f64,
}

/// `text` centred in `outline` (sheet points) at the height that fits it; `None` for an empty text or outline.
pub fn tag_in(text: &str, outline: &[[f64; 2]]) -> Option<Tag> {
    let chars = text.chars().count();
    if chars == 0 || outline.is_empty() {
        return None;
    }
    let mut lo = [f64::INFINITY; 2];
    let mut hi = [f64::NEG_INFINITY; 2];
    for p in outline {
        for k in 0..2 {
            lo[k] = lo[k].min(p[k]);
            hi[k] = hi[k].max(p[k]);
        }
    }
    let (w, h) = (hi[0] - lo[0], hi[1] - lo[1]);
    let fits = (w * FILL / (chars as f64 * WIDTH_PER_HEIGHT)).min(h * FILL);
    let height = fits.clamp(MIN_HEIGHT_MM, MAX_HEIGHT_MM);
    Some(Tag { text: text.to_string(), at: [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0], height })
}

/// A text as a DXF `TEXT` value: no control characters, `^` written so it is not read as one, and characters
/// outside ASCII as `\U+XXXX`.
fn dxf_text(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        match c {
            c if c.is_control() => {}
            '^' => out.push_str("^ "),
            ' '..='~' => out.push(c),
            c if (c as u32) <= 0xFFFF => out.push_str(&format!("\\U+{:04X}", c as u32)),
            _ => out.push('?'),
        }
    }
    out
}

/// One group: its code line and its value line, as written.
struct Group {
    code: String,
    value: String,
}

impl Group {
    fn is(&self, code: &str, value: &str) -> bool {
        self.code.trim() == code && self.value.trim() == value
    }

    fn code_is(&self, code: &str) -> bool {
        self.code.trim() == code
    }
}

fn group(code: &str, value: impl Into<String>) -> Group {
    Group { code: format!("{code:>3}"), value: value.into() }
}

fn n(v: f64) -> String {
    format!("{:.3}", if v.abs() < 0.0005 { 0.0 } else { v })
}

/// `dxf` with `tags` added as `TEXT` on [`LAYER`].
///
/// # Errors
/// `command-failed` on `drawing.export`, naming what is missing, when the DXF has no handle seed, layer table,
/// model space or entities section.
pub fn add(dxf: &str, tags: &[Tag]) -> Result<String, Error> {
    if tags.is_empty() {
        return Ok(dxf.to_string());
    }
    let missing = |what: &str| Error::command("drawing.export", format!("its DXF has no {what}, so the tags could not be added"));
    let eol = if dxf.contains("\r\n") { "\r\n" } else { "\n" };
    let lines: Vec<&str> = dxf.split('\n').map(|l| l.strip_suffix('\r').unwrap_or(l)).collect();
    let mut groups: Vec<Group> = lines.chunks(2).filter(|c| c.len() == 2).map(|c| Group { code: c[0].into(), value: c[1].into() }).collect();
    let rest: Vec<&str> = if lines.len() % 2 == 1 { lines.last().copied().into_iter().collect() } else { Vec::new() };

    let find = |groups: &[Group], from: usize, pred: &dyn Fn(&Group) -> bool| groups.iter().skip(from).position(pred).map(|i| i + from);
    let seed_at = find(&groups, 0, &|g| g.is("9", "$HANDSEED")).filter(|&i| groups.get(i + 1).is_some_and(|g| g.code_is("5"))).map(|i| i + 1);
    let seed_at = seed_at.ok_or_else(|| missing("handle seed"))?;
    let mut next = u64::from_str_radix(groups[seed_at].value.trim(), 16).map_err(|_| missing("readable handle seed"))?;

    let table = (0..groups.len().saturating_sub(1))
        .find(|&i| groups[i].is("0", "TABLE") && groups[i + 1].is("2", "LAYER"))
        .ok_or_else(|| missing("layer table"))?;
    let table_handle = groups.get(table + 2).filter(|g| g.code_is("5")).map(|g| g.value.trim().to_string()).ok_or_else(|| missing("layer table"))?;
    let endtab = find(&groups, table, &|g| g.is("0", "ENDTAB")).ok_or_else(|| missing("layer table"))?;
    let first_record = find(&groups, table + 1, &|g| g.code_is("0")).unwrap_or(endtab);
    let count_at = (table..first_record).find(|&i| groups[i].code_is("70"));
    let plot_style = (table..endtab).find(|&i| groups[i].code_is("390")).map(|i| groups[i].value.trim().to_string());

    let model = find(&groups, 0, &|g| g.is("2", "*Model_Space")).ok_or_else(|| missing("model space"))?;
    let record = (0..model).rev().find(|&i| groups[i].code_is("0")).ok_or_else(|| missing("model space"))?;
    let model_handle =
        (record..model).find(|&i| groups[i].code_is("5")).map(|i| groups[i].value.trim().to_string()).ok_or_else(|| missing("model space"))?;

    let entities = (0..groups.len().saturating_sub(1))
        .find(|&i| groups[i].is("0", "SECTION") && groups[i + 1].is("2", "ENTITIES"))
        .ok_or_else(|| missing("entities section"))?;
    let endsec = find(&groups, entities, &|g| g.is("0", "ENDSEC")).ok_or_else(|| missing("entities section"))?;

    let mut handle = || {
        let h = format!("{next:X}");
        next += 1;
        h
    };
    let layer_handle = handle();
    let mut layer = vec![
        group("0", "LAYER"),
        group("5", layer_handle),
        group("330", table_handle),
        group("100", "AcDbSymbolTableRecord"),
        group("100", "AcDbLayerTableRecord"),
        group("2", LAYER),
        group("70", "0"),
        group("62", "7"),
        group("6", "Continuous"),
        group("370", "25"),
    ];
    if let Some(p) = plot_style {
        layer.push(group("390", p));
    }
    let mut texts = Vec::new();
    for t in tags {
        let (x, y) = (n(t.at[0]), n(t.at[1]));
        texts.extend([
            group("0", "TEXT"),
            group("5", handle()),
            group("330", model_handle.clone()),
            group("100", "AcDbEntity"),
            group("8", LAYER),
            group("100", "AcDbText"),
            group("10", x.clone()),
            group("20", y.clone()),
            group("30", "0.0"),
            group("40", n(t.height)),
            group("1", dxf_text(&t.text)),
            group("7", "Standard"),
            group("72", "1"),
            group("11", x),
            group("21", y),
            group("31", "0.0"),
            group("100", "AcDbText"),
            group("73", "2"),
        ]);
    }
    // From the back, so the places found stay right.
    groups.splice(endsec..endsec, texts);
    groups.splice(endtab..endtab, layer);
    if let Some(i) = count_at {
        let count: u64 = groups[i].value.trim().parse().unwrap_or(0);
        groups[i].value = (count + 1).to_string();
    }
    groups[seed_at].value = format!("{next:X}");

    let mut out = String::with_capacity(dxf.len() + tags.len() * 256);
    for g in &groups {
        out.push_str(&g.code);
        out.push_str(eol);
        out.push_str(&g.value);
        out.push_str(eol);
    }
    for r in rest {
        out.push_str(r);
    }
    Ok(out)
}
