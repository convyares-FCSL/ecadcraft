//! The built-in project settings this crate computes with, as data.
//!
//! # Semantics
//! - A project setting left unchosen (`None` in [`crate::ProjectSettings`]) reads its value from
//!   [`builtins`]; a chosen one is kept, even when it equals the built-in.
//! - **Read from the text of the libraries,** `library/iso` and `library/base` ([`TEXTS`]), and not from the library files in the program as
//!   every other value is: what reads those stands on this crate. The registry has the same values from the library files, and a test holds
//!   the two to each other.
//! - Parsed once, on first use. A value missing or out of range in the file (not reachable in a
//!   tested build) takes its safe value: the low end of its range or its first word; never a crash.
//!
//! Excluded: kinds, ranges and labels (the registry's), the standard level (this crate reads the
//! project's own value or the built-in), and reading any file from disk.

use std::sync::OnceLock;

use crate::ReferenceStyle;
use crate::document::sheet::{Margins, SheetSpec, parse_margins};
use crate::geometry::colour::ColourWords;

/// The default values of the two libraries, the nearest layer first.
const TEXTS: [&str; 2] = [include_str!("../../../../library/iso/defaults.toml"), include_str!("../../../../library/base/defaults.toml")];

/// Registry key of the tag padding.
pub const TAG_PADDING: &str = "tags.padding";
/// Registry key of the wire number digits.
pub const WIRE_DIGITS: &str = "wiring.digits";
/// Registry key of the colour style.
pub const COLOUR_STYLE: &str = "wiring.colour_style";
/// Registry key of the page number step.
pub const PAGE_NUMBER_STEP: &str = "page.number_step";
/// Registry key of the project sheet.
pub const SHEET: &str = "page.sheet";
/// Registry key of the reference style.
pub const REFERENCE_STYLE: &str = "print.reference_style";

/// Registry key of the height of the built-in title block.
pub const TITLE_BLOCK_HEIGHT: &str = "page.title_block.height";

/// Every key [`builtins`] reads. It reads the margins of a frame too, which are a field of the frame styles.
pub const KEYS: &[&str] = &[
    TAG_PADDING,
    crate::naming::tag::DASH_KEY,
    crate::naming::tag::CASE_KEY,
    WIRE_DIGITS,
    COLOUR_STYLE,
    PAGE_NUMBER_STEP,
    SHEET,
    REFERENCE_STYLE,
    TITLE_BLOCK_HEIGHT,
];

/// The least and the most height of the built-in title block, in millimetres: under its two upper rows at their highest a third still fits.
pub const TITLE_BLOCK_HEIGHTS: (f64, f64) = (40.0, 100.0);

/// The most a page number may step by (a guard, not a preference).
pub const MAX_PAGE_NUMBER_STEP: u32 = 1000;

/// The built-in project settings.
#[derive(Debug, Clone, PartialEq)]
pub struct Builtins {
    pub tag_padding: u8,
    /// A word of [`crate::naming::tag::DASH_WORDS`].
    pub tag_dash: &'static str,
    /// A word of [`crate::naming::tag::CASE_WORDS`].
    pub tag_case: &'static str,
    pub wire_digits: u8,
    pub colour_style: ColourWords,
    pub page_number_step: u32,
    pub sheet: SheetSpec,
    pub reference_style: ReferenceStyle,
    /// In millimetres.
    pub title_block_height: f64,
    /// Those of a frame that says none.
    pub margins: Margins,
}

/// The built-in project settings, read once.
pub fn builtins() -> &'static Builtins {
    static B: OnceLock<Builtins> = OnceLock::new();
    B.get_or_init(|| load(&TEXTS))
}

/// Read the built-ins from `texts`, each from the first that has it; one missing or out of range takes its safe value.
fn load(texts: &[&str]) -> Builtins {
    let tables: Vec<toml::Table> = texts.iter().filter_map(|t| toml::from_str(t).ok()).collect();
    let get = |key: &str| tables.iter().find_map(|t| t.get("values")?.get(key));
    let int = |key: &str, lo: i64, hi: i64| get(key).and_then(toml::Value::as_integer).filter(|n| (lo..=hi).contains(n));
    let word =
        |key: &str, words: &'static [&'static str]| get(key).and_then(toml::Value::as_str).and_then(|s| words.iter().copied().find(|w| *w == s));
    let small = |key: &str, max: u8| int(key, 1, i64::from(max)).and_then(|n| u8::try_from(n).ok()).unwrap_or(1);
    let length = |key: &str| get(key).and_then(|v| v.as_float().or_else(|| v.as_integer().map(|n| n as f64)));
    let (lowest, highest) = TITLE_BLOCK_HEIGHTS;
    let margins = tables.iter().find_map(|t| t.get("fields")?.get("frame")?.get("margins")?.as_str().and_then(parse_margins));
    Builtins {
        tag_padding: small(TAG_PADDING, crate::naming::tag::MAX_PADDING),
        tag_dash: word(crate::naming::tag::DASH_KEY, crate::naming::tag::DASH_WORDS).unwrap_or(crate::naming::tag::DASH_WORDS[0]),
        tag_case: word(crate::naming::tag::CASE_KEY, crate::naming::tag::CASE_WORDS).unwrap_or(crate::naming::tag::CASE_WORDS[0]),
        wire_digits: small(WIRE_DIGITS, crate::connectivity::wiring::MAX_DIGITS),
        colour_style: word(COLOUR_STYLE, crate::connectivity::wiring::COLOUR_STYLE_WORDS)
            .and_then(<ColourWords as crate::naming::words::Word>::parse)
            .unwrap_or_default(),
        page_number_step: int(PAGE_NUMBER_STEP, 1, i64::from(MAX_PAGE_NUMBER_STEP)).and_then(|n| u32::try_from(n).ok()).unwrap_or(1),
        sheet: get(SHEET).and_then(toml::Value::as_str).and_then(|s| SheetSpec::parse(s).ok()).unwrap_or_default(),
        reference_style: word(REFERENCE_STYLE, ReferenceStyle::WORDS).and_then(ReferenceStyle::parse).unwrap_or(ReferenceStyle::PageZone),
        title_block_height: length(TITLE_BLOCK_HEIGHT).filter(|h| (lowest..=highest).contains(h)).unwrap_or(lowest),
        margins: margins.unwrap_or(Margins { left: 0.0, right: 0.0, bottom: 0.0, top: 0.0 }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_built_ins_are_today_s_values() {
        let b = builtins();
        assert_eq!((b.tag_padding, b.tag_dash, b.tag_case, b.wire_digits), (2, "yes", "upper", 2));
        assert_eq!((b.colour_style, b.page_number_step, b.reference_style), (ColourWords::Code2, 1, ReferenceStyle::PageZone));
        assert_eq!(b.sheet, SheetSpec::default());
    }

    #[test]
    fn each_key_stands_in_one_of_the_libraries() {
        let has = |text: &str, key: &str| toml::from_str::<toml::Table>(text).unwrap()["values"].get(key).is_some();
        for key in KEYS {
            assert_eq!(TEXTS.iter().filter(|t| has(t, key)).count(), 1, "{key}");
        }
    }

    #[test]
    fn a_damaged_file_gives_safe_values_never_a_crash() {
        for text in ["", "not toml [[[", "[values]\n\"tags.padding\" = 99\n\"page.sheet\" = \"B9\"\n\"tags.dash\" = 7\n"] {
            let b = load(&[text]);
            assert_eq!((b.tag_padding, b.tag_dash, b.page_number_step), (1, "yes", 1), "{text:?}");
            assert!(b.sheet.check().is_ok());
        }
    }
}
