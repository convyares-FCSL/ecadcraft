//! The default values that no list of settings shows: a library gives them, and a person sets the thing they are for in its own place, such
//! as the letters of a project's cables in Devices.

use std::sync::OnceLock;

use ecad_model::naming::builtins::{TITLE_BLOCK_HEIGHT, TITLE_BLOCK_HEIGHTS};
use ecad_model::objects::title_block::{MAX_TEXT_MM, MIN_TEXT_MM};
use ecad_model::objects::wire::Colours;
use ecad_model::registry::data::Slot;
use ecad_model::registry::{Entry, Kind, ProjectSource, Value};

const fn unlisted(key: &'static str, label: &'static str, group: &'static str, kind: Kind) -> Entry {
    Entry { key, label, group, kind, slot: Slot::new(&crate::defaults::data::DATA), levels: &[], project: ProjectSource::Settings(|_| None) }
}

const LETTERS: Kind = Kind::Parsed { max_chars: 8, parse: |t| ecad_model::naming::prefix::TagPrefix::stored(t).is_some() };

/// What the tags of cables start with where the project says nothing else.
pub(crate) static CABLE_PREFIX: Entry = unlisted("cable.prefix", "Cable prefix", "Tags", LETTERS);

/// What the tags of busbars start with where the project says nothing else.
pub(crate) static BUSBAR_PREFIX: Entry = unlisted("busbar.prefix", "Busbar prefix", "Tags", LETTERS);

/// The colours offered first for a wire or a core, with commas between them.
pub(crate) static USUAL_COLOURS: Entry = unlisted(
    "wiring.usual_colours",
    "Usual colours",
    "Wires",
    Kind::Parsed { max_chars: 200, parse: |t| t.split(',').all(|c| Colours::parse(c).is_some()) },
);

/// How many positions a jumper bar has where neither its strip nor the project says.
pub(crate) static JUMPER_BAR: Entry = unlisted("strip.jumper_bar", "Jumper bar", "Terminal strips", Kind::Number { min: 1.0, max: 1000.0 });

/// The height of the built-in title block, in millimetres. `ecad_model::document::sheet::title_block_height` gives it.
static BLOCK_HEIGHT: Entry =
    unlisted(TITLE_BLOCK_HEIGHT, "Title block height", "Title block", Kind::Length { min: TITLE_BLOCK_HEIGHTS.0, max: TITLE_BLOCK_HEIGHTS.1 });

/// The numbers of `text`, with commas between them, when each is between `least` and `most` and no two next to each other are out of order.
fn numbers(text: &str, least: f64, most: f64, in_order: fn(f64, f64) -> bool) -> Option<Vec<f64>> {
    let all: Vec<f64> = text.split(',').map(|n| n.trim().parse().ok().filter(|x| (least..=most).contains(x))).collect::<Option<_>>()?;
    all.windows(2).all(|w| matches!(w, [a, b] if in_order(*a, *b))).then_some(all)
}

fn rising(text: &str, least: f64, most: f64) -> bool {
    numbers(text, least, most, |a, b| a < b).is_some()
}

/// The text sizes offered for a title block, in millimetres, the smallest first.
pub(crate) static TEXT_SIZES: Entry = unlisted(
    "page.title_block.text_sizes",
    "Text sizes offered",
    "Title block",
    Kind::Parsed { max_chars: 200, parse: |t| rising(t, MIN_TEXT_MM, MAX_TEXT_MM) },
);

/// The thicknesses offered for a line, in millimetres, the thinnest first.
pub(crate) static THICKNESSES: Entry =
    unlisted("line.thicknesses", "Thicknesses offered", "Lines", Kind::Parsed { max_chars: 200, parse: |t| rising(t, 0.13, 2.11) });

/// The scales a drawing under a page is placed at (paper mm for a mm of it), the largest first.
pub(crate) static UNDERLAY_SCALES: Entry = unlisted(
    "underlay.scales",
    "Scales of a drawing under a page",
    "Pages",
    Kind::Parsed { max_chars: 200, parse: |t| numbers(t, 0.0001, 100.0, |a, b| a > b).is_some() },
);

/// A dash and the gap after it, in millimetres.
const DASH: Kind = Kind::Parsed { max_chars: 20, parse: |t| numbers(t, 0.05, 50.0, |_, _| true).is_some_and(|all| all.len() == 2) };

/// The dashed line type: its dash and its gap.
pub(crate) static DASHED: Entry = unlisted("line.dashed", "Dashed line", "Lines", DASH);

/// The dash-dot line type: its dash, and the gap on either side of its dot.
pub(crate) static DASHDOT: Entry = unlisted("line.dashdot", "Dash-dot line", "Lines", DASH);

/// The dashes of a busbar: one, and the gap after it.
pub(crate) static BUSBAR: Entry = unlisted("line.busbar", "Busbar line", "Lines", DASH);

/// Who signs the I/O test sheet, with commas between them.
pub(crate) static SIGNED_BY: Entry = unlisted(
    "plc.test_sheet.signed_by",
    "Who signs the test sheet",
    "PLC",
    Kind::Parsed { max_chars: 200, parse: |t| t.split(',').all(|who| !who.trim().is_empty()) && t.split(',').count() <= 8 },
);

/// Every entry of this file.
pub(crate) static ENTRIES: &[&Entry] = &[
    &super::settings::SHEET,
    &CABLE_PREFIX,
    &BUSBAR_PREFIX,
    &USUAL_COLOURS,
    &JUMPER_BAR,
    &BLOCK_HEIGHT,
    &TEXT_SIZES,
    &THICKNESSES,
    &UNDERLAY_SCALES,
    &DASHED,
    &DASHDOT,
    &BUSBAR,
    &SIGNED_BY,
];

/// The text a library gives for `entry`.
pub(crate) fn text(entry: &'static Entry) -> &'static str {
    if let Value::Text(t) = entry.builtin() { t } else { "" }
}

/// The parts of the text a library gives for `entry`, between its commas, read once into `kept`.
pub(crate) fn parts(entry: &'static Entry, kept: &'static OnceLock<Vec<&'static str>>) -> &'static [&'static str] {
    kept.get_or_init(|| text(entry).split(',').map(str::trim).filter(|t| !t.is_empty()).collect())
}

/// The numbers a library gives for `entry`, read once into `kept`.
pub(crate) fn figures(entry: &'static Entry, kept: &'static OnceLock<Vec<f64>>) -> &'static [f64] {
    kept.get_or_init(|| text(entry).split(',').filter_map(|t| t.trim().parse().ok()).collect())
}

/// The dash and the gap that a library gives for `entry`; a line without a gap when it gives none (not reachable in a tested build).
pub(crate) fn dash(entry: &'static Entry, kept: &'static OnceLock<Vec<f64>>) -> [f64; 2] {
    if let [dash, gap] = figures(entry, kept) { [*dash, *gap] } else { [1.0, 0.0] }
}
