//! Which of a cable's shields are earthed at which end, in the words its drawing says.
//!
//! # Semantics
//! - An end stores only what a person said ([`ecad_model::document::doc::cable::EndPlan::shield_earthed`]): which of the
//!   cable's shields are joined to earth there, or `none` for an end left open. An end nobody said anything about is not
//!   named: the line says what is known and nothing more.
//! - The overall shield and the shields of pairs are two lines when the cable has both, for they are often earthed at
//!   different ends.
//! - An end is named by the devices its cores land on, which are what a person at the cabinet looks for; by its place
//!   when there are more than two; by its plan while nothing lands there.

use ecad_model::objects::styles::cable::Shield;
use ecad_model::{CableId, Document};

use super::ends::Ends;
use super::{Side, plan_words, shield};
use crate::checks::Sentence;
use crate::language::{Language, Prints};

/// The most devices an end is named by; an end with more is named by its place.
const NAMED_DEVICES: usize = 2;

/// Whether `s` has an overall shield.
pub(crate) fn overall(s: Shield) -> bool {
    matches!(s, Shield::Overall | Shield::OverallAndPairs)
}

/// Whether `s` has a shield round each pair.
pub(crate) fn pairs(s: Shield) -> bool {
    matches!(s, Shield::Pairs | Shield::OverallAndPairs)
}

/// What is earthed at end `side` of cable `k`, of the shields it has; `None` while nobody said, or with no shield.
pub fn earthed(doc: &Document, k: CableId, side: Side) -> Option<Shield> {
    let (has, _) = shield(doc, k).filter(|(s, _)| *s != Shield::None)?;
    let said = side.plan(&doc.cables().get(&k)?.ends).shield_earthed?;
    Some(match (overall(has) && overall(said), pairs(has) && pairs(said)) {
        (true, true) => Shield::OverallAndPairs,
        (true, false) => Shield::Overall,
        (false, true) => Shield::Pairs,
        (false, false) => Shield::None,
    })
}

/// Whether cable `k` says of either end what is earthed there, so its drawing names its ends.
pub(crate) fn says_ends(doc: &Document, k: CableId) -> bool {
    doc.cables().get(&k).is_some_and(|c| c.ends.from.shield_earthed.is_some() || c.ends.to.shield_earthed.is_some())
}

/// End `side` of cable `k` as its drawing names it (see the module).
fn end_name(doc: &Document, k: CableId, ends: &Ends, side: Side) -> String {
    let mut tags: Vec<String> = ends.devices(side).filter_map(|d| crate::devices::tags::tag_shown_of(doc, d)).collect();
    tags.sort_by(|a, b| crate::locations::natural_cmp(a, b));
    tags.dedup();
    let places = ends.places(doc, side);
    match places.first() {
        Some(place) if tags.len() > NAMED_DEVICES && places.len() == 1 && ends.places(doc, side.other()) != places => place.clone(),
        _ if !tags.is_empty() => crate::wires::words::first_words(&tags, NAMED_DEVICES),
        _ => plan_words(doc, k, side).unwrap_or_else(|| Language::of(doc).say(side.words()).to_string()),
    }
}

/// The lines a cable's drawing says about its earthed shields, in the project's drawing language: `Shield earthed at
/// -X1 only`. None while no end says anything, or with no shield.
pub fn earthed_lines(doc: &Document, k: CableId) -> Vec<String> {
    let said = Side::BOTH.map(|side| earthed(doc, k, side));
    let Some((has, _)) = shield(doc, k) else { return Vec::new() };
    if said == [None, None] {
        return Vec::new();
    }
    let ends = super::ends::ends(doc, k);
    let lang = Language::of(doc);
    let both = has == Shield::OverallAndPairs;
    let line = |of: fn(Shield) -> bool, words: [&'static str; 5]| {
        let at = said.map(|s| s.map(of));
        let name = |side| end_name(doc, k, &ends, side);
        let [two, only, one, none, open] = words;
        let s = match at {
            [Some(true), Some(true)] => Sentence::new(two).with("a", name(Side::From)).with("b", name(Side::To)),
            [Some(true), Some(false)] => Sentence::new(only).with("a", name(Side::From)),
            [Some(false), Some(true)] => Sentence::new(only).with("a", name(Side::To)),
            [Some(true), None] => Sentence::new(one).with("a", name(Side::From)),
            [None, Some(true)] => Sentence::new(one).with("a", name(Side::To)),
            [Some(false), Some(false)] => Sentence::new(none),
            [Some(false), None] => Sentence::new(open).with("a", name(Side::From)),
            [None, Some(false)] => Sentence::new(open).with("a", name(Side::To)),
            [None, None] => return None,
        };
        Some(lang.said(&s))
    };
    let whole = match both {
        true => [
            "Overall shield earthed at {a} and {b}",
            "Overall shield earthed at {a} only",
            "Overall shield earthed at {a}",
            "Overall shield not earthed",
            "Overall shield not earthed at {a}",
        ],
        false => [
            "Shield earthed at {a} and {b}",
            "Shield earthed at {a} only",
            "Shield earthed at {a}",
            "Shield not earthed",
            "Shield not earthed at {a}",
        ],
    };
    let of_pairs = [
        "Pair shields earthed at {a} and {b}",
        "Pair shields earthed at {a} only",
        "Pair shields earthed at {a}",
        "Pair shields not earthed",
        "Pair shields not earthed at {a}",
    ];
    let mut out = Vec::new();
    if overall(has) {
        out.extend(line(overall, whole));
    }
    if pairs(has) {
        out.extend(line(pairs, of_pairs));
    }
    out
}
