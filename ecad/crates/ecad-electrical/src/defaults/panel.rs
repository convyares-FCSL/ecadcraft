//! The defaults: the `panel` area, standard and project. A new enclosure's sizes, the snap step on a
//! panel layout page, the size a device with no datasheet size is placed at, and what a trunking
//! run's fill estimate reads (its limit, the reach beside a run, the size list, wire outer diameters).
//!
//! Read them through the readers here, not by key. Sizes are typed as millimetres split by `x`
//! (`600x800x250`); a list separates its items by commas. Wire outer diameters are user data: the
//! built-in is `none`, and a cross-section with no diameter makes a run's fill `no data`.

use ecad_model::Document;
use ecad_model::objects::panel::{MAX_MM, Size2, Size3};
use ecad_model::registry::data::Slot;
use ecad_model::registry::{Entry, Kind, Level, ProjectSource, Scope};

const GROUP: &str = "Panel";
const SP: &[Level] = &[Level::Standard, Level::Project];
/// The word an empty list is stored as.
pub(crate) const NONE: &str = "none";

const fn entry(key: &'static str, label: &'static str, kind: Kind) -> Entry {
    Entry { key, label, group: GROUP, kind, slot: Slot::new(&crate::defaults::data::DATA), levels: SP, project: ProjectSource::Property }
}

/// One length in millimetres: a positive number up to the panel limit.
fn mm(s: &str) -> Option<f64> {
    let v: f64 = s.trim().parse().ok()?;
    (v.is_finite() && v > 0.0 && v <= MAX_MM).then_some(v)
}

/// `n` lengths split by `x` or `×` (`600x800x250`), each positive.
pub(crate) fn lengths(s: &str, n: usize) -> Option<Vec<f64>> {
    let v: Vec<f64> = s.split(['x', 'X', '\u{d7}']).map(mm).collect::<Option<_>>()?;
    (v.len() == n).then_some(v)
}

/// A width × height × depth.
pub(crate) fn size3(s: &str) -> Option<Size3> {
    lengths(s, 3).and_then(|v| match v.as_slice() {
        [w, h, d] => Some(Size3::new(*w, *h, *d)),
        _ => None,
    })
}

/// A width × height.
pub(crate) fn size2(s: &str) -> Option<Size2> {
    lengths(s, 2).and_then(|v| match v.as_slice() {
        [w, h] => Some(Size2::new(*w, *h)),
        _ => None,
    })
}

/// Trunking sizes, width × depth, comma separated (`25x40, 40x60`): at least one, each once.
pub(crate) fn trunking_sizes(s: &str) -> Option<Vec<(f64, f64)>> {
    let mut out: Vec<(f64, f64)> = Vec::new();
    for item in s.split(',') {
        let v = lengths(item, 2)?;
        let pair = match v.as_slice() {
            [w, d] => (*w, *d),
            _ => return None,
        };
        if out.contains(&pair) {
            return None;
        }
        out.push(pair);
    }
    (!out.is_empty()).then_some(out)
}

/// Wire outer diameters by cross-section, `mm²=mm` comma separated (`1.5=2.9, 2.5=3.5`), each
/// cross-section once; `none` is the empty table.
pub(crate) fn outer_diameters(s: &str) -> Option<Vec<(f64, f64)>> {
    if s.trim().eq_ignore_ascii_case(NONE) {
        return Some(Vec::new());
    }
    let mut out: Vec<(f64, f64)> = Vec::new();
    for item in s.split(',') {
        let (a, d) = item.split_once('=')?;
        let (a, d) = (mm(a)?, mm(d)?);
        if out.iter().any(|(x, _)| *x == a) {
            return None;
        }
        out.push((a, d));
    }
    Some(out)
}

pub(crate) static ENCLOSURE_SIZE: Entry =
    entry("panel.enclosure.size", "New enclosure W \u{d7} H \u{d7} D", Kind::Parsed { max_chars: 40, parse: |s| size3(s).is_some() });
pub(crate) static PLATE_MARGIN: Entry = entry("panel.plate.margin", "Mounting plate margin", Kind::Length { min: 0.0, max: 500.0 });
pub(crate) static SNAP: Entry = entry("panel.snap", "Snap step", Kind::Length { min: 0.5, max: 100.0 });
pub(crate) static PLACEHOLDER: Entry =
    entry("panel.placeholder", "Size of a device with no size, W \u{d7} H", Kind::Parsed { max_chars: 40, parse: |s| size2(s).is_some() });
pub(crate) static FILL_LIMIT: Entry = entry("panel.trunking.fill_limit", "Trunking fill limit (%)", Kind::Number { min: 1.0, max: 100.0 });
pub(crate) static REACH: Entry = entry("panel.trunking.reach", "Reach of a trunking run", Kind::Length { min: 0.0, max: 1000.0 });
pub(crate) static SIZES: Entry =
    entry("panel.trunking.sizes", "Trunking sizes, W \u{d7} D", Kind::Parsed { max_chars: 400, parse: |s| trunking_sizes(s).is_some() });
pub(crate) static OUTER_DIAMETER: Entry = entry(
    "panel.wire.outer_diameter",
    "Wire outer diameters (mm\u{b2}=mm)",
    Kind::Parsed { max_chars: 400, parse: |s| outer_diameters(s).is_some() },
);

/// Every entry of this file.
pub static ENTRIES: &[&Entry] = &[&ENCLOSURE_SIZE, &PLATE_MARGIN, &SNAP, &PLACEHOLDER, &FILL_LIMIT, &REACH, &SIZES, &OUTER_DIAMETER];

fn text(doc: &Document, e: &Entry) -> String {
    ecad_model::registry::resolve(doc, e, Scope::project()).text()
}

fn length(doc: &Document, e: &Entry) -> f64 {
    ecad_model::registry::resolve(doc, e, Scope::project()).number()
}

/// A new enclosure's outer size (`panel.enclosure.size`).
pub fn enclosure_size(doc: &Document) -> Size3 {
    size3(&text(doc, &ENCLOSURE_SIZE)).unwrap_or(Size3::new(600.0, 800.0, 250.0))
}

/// The margin between a new enclosure's outer size and its mounting plate, each side (`panel.plate.margin`).
pub fn plate_margin(doc: &Document) -> f64 {
    length(doc, &PLATE_MARGIN)
}

/// The snap step on a panel layout page's faces (`panel.snap`).
pub fn snap(doc: &Document) -> f64 {
    length(doc, &SNAP)
}

/// The size a device with no datasheet size is placed at (`panel.placeholder`).
pub fn placeholder(doc: &Document) -> Size2 {
    size2(&text(doc, &PLACEHOLDER)).unwrap_or(Size2::new(45.0, 90.0))
}

/// A trunking run's fill limit in per cent, when the run sets none (`panel.trunking.fill_limit`).
pub fn fill_limit(doc: &Document) -> f64 {
    ecad_model::registry::resolve(doc, &FILL_LIMIT, Scope::project()).number()
}

/// How far beside a trunking run a footprint counts as feeding it (`panel.trunking.reach`).
pub fn reach(doc: &Document) -> f64 {
    length(doc, &REACH)
}

/// The trunking sizes a fill suggestion picks from, width × depth (`panel.trunking.sizes`).
pub fn sizes(doc: &Document) -> Vec<(f64, f64)> {
    trunking_sizes(&text(doc, &SIZES)).unwrap_or_default()
}

/// Wire outer diameters by cross-section, mm² to mm (`panel.wire.outer_diameter`); empty until typed.
pub fn outer_diameter_table(doc: &Document) -> Vec<(f64, f64)> {
    outer_diameters(&text(doc, &OUTER_DIAMETER)).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn panel_values_read_as_sizes_and_lists() {
        assert_eq!(size3("600 x 800\u{d7}250"), Some(Size3::new(600.0, 800.0, 250.0)));
        assert_eq!(size3("600x800"), None);
        assert_eq!(size2("45x0"), None);
        assert_eq!(trunking_sizes("25x40, 40x60"), Some(vec![(25.0, 40.0), (40.0, 60.0)]));
        assert_eq!(trunking_sizes("25x40, 25x40"), None);
        assert_eq!(outer_diameters("none"), Some(Vec::new()));
        assert_eq!(outer_diameters("1.5=2.9, 2.5=3.5"), Some(vec![(1.5, 2.9), (2.5, 3.5)]));
        assert_eq!(outer_diameters("1.5=2.9, 1.5=3"), None);
        assert_eq!(outer_diameters("1.5"), None);
    }

    #[test]
    fn the_built_ins_are_the_owners_values() {
        let doc = Document::default();
        assert_eq!(enclosure_size(&doc), Size3::new(600.0, 800.0, 250.0));
        assert_eq!((plate_margin(&doc), snap(&doc), fill_limit(&doc)), (35.0, 5.0, 50.0));
        assert!(outer_diameter_table(&doc).is_empty(), "outer diameters are the user's data");
        let sizes = sizes(&doc);
        assert!(sizes.contains(&(60.0, 80.0)) && sizes.iter().all(|(w, d)| (25.0..=120.0).contains(w) && (25.0..=120.0).contains(d)));
    }
}
