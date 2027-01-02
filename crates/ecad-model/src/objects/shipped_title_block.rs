//! A title block as a library writes it: a text file for each, in `title_blocks/`.
//!
//! # Semantics
//! - A file says which frame's block it is ([`Shipped::frame`]) and the block itself, in the words a project stores ([`read`]). It is the one
//!   reader of such a file, for the reader of libraries too, and says what is wrong and where.
//! - The block of the base library is part of the program and read once ([`house`]): what every frame draws that no library and no project gives
//!   a block. It stands under the frame `sheet`, whose block every frame without one of its own takes.
//!
//! Excluded: what a block may say ([`crate::objects::title_block`]), and which block a page draws ([`crate::document::sheet`]).

use std::ops::Range;
use std::sync::OnceLock;

use serde::Deserialize;
use toml::Spanned;

use crate::objects::styles::StyleName;
use crate::objects::title_block::{BlockItem, Narrow, TitleBlockLayout, Track};

/// How a file is written.
const FORMAT: u32 = 1;
/// The file of the base library.
const HOUSE: &str = include_str!("../../../../library/base/title_blocks/house.toml");

/// A title block of a library.
#[derive(Debug, Clone, PartialEq)]
pub struct Shipped {
    pub key: String,
    pub name: StyleName,
    /// The word of the frame whose block it is.
    pub frame: String,
    pub block: TitleBlockLayout,
}

/// What is wrong in a title block's file.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{what}. {write}")]
pub struct WrongBlock {
    /// The bytes of the text it is about.
    pub at: Range<usize>,
    pub what: String,
    /// What to write instead; empty where `what` says it.
    pub write: String,
}

/// A file, word by word.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Says {
    format: Spanned<u32>,
    key: Spanned<String>,
    name: Spanned<String>,
    frame: Spanned<String>,
    size: Spanned<(f64, f64)>,
    #[serde(default)]
    columns: Vec<Track>,
    #[serde(default)]
    rows: Vec<Track>,
    narrow: Option<Narrow>,
    items: Vec<BlockItem>,
}

/// The title block that the file `text` says.
///
/// # Errors
/// What is wrong in it first, and where.
pub fn read(text: &str) -> Result<Shipped, WrongBlock> {
    let wrong = |at: Range<usize>, what: String, write: String| Err(WrongBlock { at, what, write });
    let says: Says = match toml::from_str(text) {
        Ok(says) => says,
        Err(e) => return wrong(e.span().unwrap_or(0..0), e.message().to_string(), String::new()),
    };
    if *says.format.get_ref() != FORMAT {
        return wrong(says.format.span(), format!("only format {FORMAT} is known"), "Open it with a newer ECADCraft".into());
    }
    let name = match says.name.get_ref().parse::<StyleName>() {
        Ok(name) => name,
        Err(e) => return wrong(says.name.span(), format!("`name`: {e}"), "Write another".into()),
    };
    let key = says.key.get_ref().clone();
    for (word, at) in [(&key, says.key.span()), (says.frame.get_ref(), says.frame.span())] {
        if word.is_empty() || !word.bytes().all(|b| matches!(b, b'a'..=b'z' | b'0'..=b'9' | b'_')) {
            return wrong(at, format!("`{word}` is no key"), "Write it in a to z, 0 to 9 and _".into());
        }
    }
    let block = TitleBlockLayout { size: *says.size.get_ref(), columns: says.columns, rows: says.rows, narrow: says.narrow, items: says.items };
    if let Err(e) = block.check() {
        return wrong(says.size.span(), e.to_string().trim_end_matches('.').to_string(), String::new());
    }
    if block.logos().next().is_some() {
        return wrong(0..0, "a logo names an image of a project".into(), "Leave `image` out: the logo of the company or the project is drawn".into());
    }
    Ok(Shipped { key, name, frame: says.frame.get_ref().clone(), block })
}

/// The title block of the base library. An empty one, as high as a block is at least, when it does not read (not reachable in a tested build).
pub fn house() -> &'static TitleBlockLayout {
    static HOUSE_BLOCK: OnceLock<TitleBlockLayout> = OnceLock::new();
    HOUSE_BLOCK.get_or_init(|| read(HOUSE).map(|s| s.block).unwrap_or_else(|_| TitleBlockLayout::blank(100.0, 1.0)))
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn the_block_of_the_base_reads_and_is_the_sheets() {
        let s = read(HOUSE).unwrap();
        assert_eq!((s.key.as_str(), s.frame.as_str()), ("house", "sheet"));
        assert!(s.block.spans_the_frame());
        assert_eq!(house(), &s.block);
    }
}
