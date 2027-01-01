//! What is said of symbols locked in place that something would have moved.

use std::collections::BTreeSet;

use ecad_model::{Document, RepresentationId, Subject};

use crate::devices::tags::tag_words;

/// The sentence for locked symbols that something would have moved: `alone` when nothing else moved with them.
pub fn stayed(doc: &Document, held: &BTreeSet<RepresentationId>, alone: bool) -> String {
    let tag = |r: &RepresentationId| match doc.representations().get(r).map(|r| r.subject) {
        Some(Subject::Device(c)) => Some(tag_words(doc, c)),
        _ => None,
    };
    let mut tags: Vec<String> = held.iter().filter_map(tag).collect();
    tags.sort();
    tags.dedup();
    let more = tags.len().saturating_sub(MOST_TAGS);
    tags.truncate(MOST_TAGS);
    let mut who = tags.join(", ");
    if more > 0 {
        who = format!("{who} and {more} more");
    }
    let (is, it) = if held.len() == 1 { ("is", "it") } else { ("are", "them") };
    if alone { format!("{who} {is} locked in place: unlock {it} to move {it}.") } else { format!("{who} {is} locked in place and stayed there.") }
}

/// Most tags the sentence names.
const MOST_TAGS: usize = 4;
