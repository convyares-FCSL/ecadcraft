//! The defaults: the `panel` area, standard and project. A new enclosure's sizes, the snap step on a
//! panel layout page, the size a device with no datasheet size is placed at, and the sizes a
//! trunking run is chosen from.
//!
//! Read them through the readers here, not by key. Sizes are typed as millimetres split by `x`
//! (`600x800x250`); a list separates its items by commas.

use ecad_model::Document;
use ecad_model::objects::panel::{MAX_MM, Size2, Size3};
use ecad_model::registry::data::Slot;
use ecad_model::registry::{Entry, Kind, Level, ProjectSource, Scope};

const GROUP: &str = "Panel";
const SP: &[Level] = &[Level::Standard, Level::Project];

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

pub(crate) static ENCLOSURE_SIZE: Entry =
    entry("panel.enclosure.size", "New enclosure W \u{d7} H \u{d7} D", Kind::Parsed { max_chars: 40, parse: |s| size3(s).is_some() });
pub(crate) static PLATE_MARGIN: Entry = entry("panel.plate.margin", "Mounting plate margin", Kind::Length { min: 0.0, max: 500.0 });
pub(crate) static SNAP: Entry = entry("panel.snap", "Snap step", Kind::Length { min: 0.5, max: 100.0 });
pub(crate) static PLACEHOLDER: Entry =
    entry("panel.placeholder", "Size of a device with no size, W \u{d7} H", Kind::Parsed { max_chars: 40, parse: |s| size2(s).is_some() });
pub(crate) static SIZES: Entry =
    entry("panel.trunking.sizes", "Trunking sizes, W \u{d7} D", Kind::Parsed { max_chars: 400, parse: |s| trunking_sizes(s).is_some() });
static VIEW_GAP: Entry = entry("panel.view_gap", "Room between views", Kind::Length { min: 5.0, max: 30.0 });
static RAIL_MARGIN: Entry = entry("panel.rail_margin", "Room round a rail shown by itself", Kind::Length { min: 0.0, max: 100.0 });
static HATCH_GAP: Entry = entry("panel.hatch_gap", "Distance between hatch lines", Kind::Length { min: 2.5, max: 30.0 });
/// Every entry of this file.
pub static ENTRIES: &[&Entry] = &[&ENCLOSURE_SIZE, &PLATE_MARGIN, &SNAP, &PLACEHOLDER, &SIZES, &VIEW_GAP, &RAIL_MARGIN, &HATCH_GAP];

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

/// The room between two views side by side on a panel layout page, paper millimetres (`panel.view_gap`).
pub fn view_gap(doc: &Document) -> f64 {
    length(doc, &VIEW_GAP)
}

/// How far the view of one rail reaches past the rail and the devices on it, millimetres of the panel (`panel.rail_margin`).
pub fn rail_margin(doc: &Document) -> f64 {
    length(doc, &RAIL_MARGIN)
}

/// The distance between the hatch lines of a trunking run, paper millimetres (`panel.hatch_gap`).
pub fn hatch_gap(doc: &Document) -> f64 {
    length(doc, &HATCH_GAP)
}

/// The size a device with no datasheet size is placed at (`panel.placeholder`).
pub fn placeholder(doc: &Document) -> Size2 {
    size2(&text(doc, &PLACEHOLDER)).unwrap_or(Size2::new(45.0, 90.0))
}

/// The trunking sizes to choose from, the first for a new run, width × depth (`panel.trunking.sizes`).
pub fn sizes(doc: &Document) -> Vec<(f64, f64)> {
    trunking_sizes(&text(doc, &SIZES)).unwrap_or_default()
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
    }

    #[test]
    fn the_built_ins_are_the_owners_values() {
        let doc = Document::default();
        assert_eq!(enclosure_size(&doc), Size3::new(600.0, 800.0, 250.0));
        assert_eq!((plate_margin(&doc), snap(&doc)), (35.0, 5.0));
        let sizes = sizes(&doc);
        assert!(sizes.contains(&(60.0, 80.0)) && sizes.iter().all(|(w, d)| (25.0..=120.0).contains(w) && (25.0..=120.0).contains(d)));
    }
}
