//! The settings of a project that this crate computes with where the project chose none: what its libraries say of them.
//!
//! # Semantics
//! - A project setting left unchosen (`None` in [`crate::ProjectSettings`]) is read by the [`crate::Document`] it is of, such as
//!   [`crate::Document::tag_padding`], from its own copies of its libraries ([`crate::registry::layers`]); a chosen one is kept, even when it
//!   equals theirs.
//! - [`builtins`] has those of the program's libraries, for what has no project at hand. The registry has the same values from the library
//!   files, and a test holds the two to each other.
//! - A value that a layer has wrong or out of range is asked of the layer below. One that none has (not reachable in a tested build) takes its
//!   safe value: the low end of its range or its first word; never a crash.
//!
//! Excluded: kinds, ranges and labels (the registry's), and reading any file from disk.

use std::sync::OnceLock;

use crate::ReferenceStyle;
use crate::connectivity::wiring::{NUMBER_AUTO_KEY, NUMBER_CORES_KEY, NUMBER_ORDER_KEY, NumberOrder, Numbering};
use crate::document::sheet::{Margins, SheetSpec, parse_margins};
use crate::geometry::colour::ColourWords;
use crate::naming::words::{Word, flag};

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

/// Every key [`Builtins`] has. It has the margins of a frame too, which are a field of the frame styles.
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
    NUMBER_AUTO_KEY,
    NUMBER_CORES_KEY,
    NUMBER_ORDER_KEY,
    crate::connectivity::number_pattern::NUMBER_PATTERN_KEY,
];

/// The least and the most height of the built-in title block, in millimetres: under its two upper rows at their highest a third still fits.
pub const TITLE_BLOCK_HEIGHTS: (f64, f64) = (40.0, 100.0);

/// The most a page number may step by (a guard, not a preference).
pub const MAX_PAGE_NUMBER_STEP: u32 = 1000;

/// The settings of a project that says none of them.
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
    pub numbering: Numbering,
    /// A pattern of wire numbers ([`crate::connectivity::number_pattern::NumberPattern`]), or `none`.
    pub number_pattern: String,
}

/// Those of the program's libraries, read once.
pub fn builtins() -> &'static Builtins {
    static B: OnceLock<Builtins> = OnceLock::new();
    B.get_or_init(crate::registry::layers::of_program)
}

impl Builtins {
    /// Each from the first text that it takes, of those that `said` gives for its key, the nearest layer first.
    pub(crate) fn read<'a>(said: impl Fn(&str) -> Vec<&'a str>, margins: Vec<&'a str>) -> Builtins {
        fn first<T>(of: Vec<&str>, read: impl Fn(&str) -> Option<T>) -> Option<T> {
            of.into_iter().find_map(read)
        }
        fn word(of: Vec<&str>, words: &'static [&'static str]) -> Option<&'static str> {
            first(of, |t| words.iter().copied().find(|w| *w == t))
        }
        let whole = |key: &str, most: u32| first(said(key), |t| t.parse::<u32>().ok().filter(|n| (1..=most).contains(n))).unwrap_or(1);
        let small = |key: &str, most: u8| u8::try_from(whole(key, u32::from(most))).unwrap_or(1);
        let yes = |key: &str| first(said(key), flag).unwrap_or(false);
        let (lowest, highest) = TITLE_BLOCK_HEIGHTS;
        Builtins {
            tag_padding: small(TAG_PADDING, crate::naming::tag::MAX_PADDING),
            tag_dash: word(said(crate::naming::tag::DASH_KEY), crate::naming::tag::DASH_WORDS).unwrap_or(crate::naming::tag::DASH_WORDS[0]),
            tag_case: word(said(crate::naming::tag::CASE_KEY), crate::naming::tag::CASE_WORDS).unwrap_or(crate::naming::tag::CASE_WORDS[0]),
            wire_digits: small(WIRE_DIGITS, crate::connectivity::wiring::MAX_DIGITS),
            colour_style: first(said(COLOUR_STYLE), <ColourWords as Word>::parse).unwrap_or_default(),
            page_number_step: whole(PAGE_NUMBER_STEP, MAX_PAGE_NUMBER_STEP),
            sheet: first(said(SHEET), |t| SheetSpec::parse(t).ok()).unwrap_or_default(),
            reference_style: first(said(REFERENCE_STYLE), ReferenceStyle::parse).unwrap_or(ReferenceStyle::PageZone),
            title_block_height: first(said(TITLE_BLOCK_HEIGHT), |t| t.parse().ok().filter(|h| (lowest..=highest).contains(h))).unwrap_or(lowest),
            margins: first(margins, parse_margins).unwrap_or(Margins { left: 0.0, right: 0.0, bottom: 0.0, top: 0.0 }),
            numbering: Numbering {
                auto: yes(NUMBER_AUTO_KEY),
                cores: yes(NUMBER_CORES_KEY),
                order: first(said(NUMBER_ORDER_KEY), <NumberOrder as Word>::parse).unwrap_or_default(),
            },
            number_pattern: said(crate::connectivity::number_pattern::NUMBER_PATTERN_KEY).first().map(ToString::to_string).unwrap_or_default(),
        }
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
    fn what_is_not_right_gives_the_next_text_and_then_a_safe_value_never_a_crash() {
        for wrong in ["", "9999", "B9", "maybe", "-1", "1e999"] {
            let b = Builtins::read(|_| vec![wrong], vec![wrong]);
            assert_eq!((b.tag_padding, b.tag_dash, b.page_number_step), (1, "yes", 1), "{wrong:?}");
            assert!(b.sheet.check().is_ok());
            let next = Builtins::read(|key| if key == PAGE_NUMBER_STEP { vec!["0", "5"] } else { vec![wrong, "3"] }, vec![wrong, "1,2,3,4"]);
            assert_eq!((next.tag_padding, next.page_number_step, next.margins.top), (3, 5, 4.0), "{wrong:?}");
        }
    }
}
