//! The gland at each end of a cable: picked by hand, chosen by rule, or none.
//!
//! # Semantics
//! - An end stores only what a person said ([`EndGland`]): a gland type picked, or that it has no gland. Anything else is
//!   worked out here on each read, so a changed cable, cable type or gland type is followed at once.
//! - A gland **suits** a cable when its diameters take the cable's outer diameter, it is for shielded cable if the cable
//!   has an overall shield to connect, and it is for armoured cable if the cable has armour. A pair's own shield ends at
//!   a terminal, never in the gland; an end marked *Shield connected inside* has no shield to connect.
//! - The **rule** picks among the gland types that say the diameters they take, suit, and have exactly the ticks the
//!   cable needs: first one with a part (what the company buys), then the smallest. A standard size says no diameters, so
//!   it is picked by hand, and the values typed for one gland (**Custom**) are that end's only.
//! - A cable whose diameter is not known has no gland chosen, and a gland picked for it is not judged on size; nor is a
//!   gland whose type says no diameters. With no such type at all there is nothing to choose from, and nothing is said.

use ecad_model::document::doc::cable::EndGland;
use ecad_model::objects::parts::{OnBom, PartLine};
use ecad_model::objects::styles::cable::Shield;
use ecad_model::{CableId, Document, StyleRef};

use crate::cables::{Side, armoured, outer_diameter, shield};
use crate::checks::{Fill, Sentence};
use crate::styles::gland::{self, CATALOGUE};
use ecad_model::geometry::units::number_text;

/// What a cable end needs of its gland.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Needs {
    /// The cable's outer diameter in millimetres, when its type says it.
    pub diameter: Option<f64>,
    /// The gland has a shield to connect.
    pub shielded: bool,
    pub armoured: bool,
}

/// What a gland type takes.
#[derive(Debug, Clone, PartialEq)]
struct Takes {
    from: Option<f64>,
    to: Option<f64>,
    shielded: bool,
    armoured: bool,
}

/// The gland at a cable end.
#[derive(Debug, Clone, PartialEq)]
pub enum AtEnd {
    /// Marked as having none.
    None,
    /// Picked by hand.
    Picked(StyleRef),
    /// Chosen by the rule.
    Chosen(StyleRef),
    /// The rule has none to give, for this reason.
    NotChosen(NotChosen),
}

/// Why the rule gives no gland.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum NotChosen {
    /// No gland type says the cable diameters it takes.
    NoRanges,
    /// The cable's outer diameter is not known.
    NoDiameter,
    /// No gland type suits.
    NoneSuits(Needs, f64),
}

impl NotChosen {
    /// The reason in words; none when there is nothing to choose from.
    pub fn said(self) -> Option<Sentence> {
        Some(match self {
            NotChosen::NoRanges => return None,
            NotChosen::NoDiameter => Sentence::new("the cable type has no outer diameter"),
            NotChosen::NoneSuits(n, d) => match (n.shielded, n.armoured) {
                (false, false) => Sentence::new("no gland type takes {diameter}"),
                (true, false) => Sentence::new("no gland type for shielded cable takes {diameter}"),
                (false, true) => Sentence::new("no gland type for armoured cable takes {diameter}"),
                (true, true) => Sentence::new("no gland type for shielded and armoured cable takes {diameter}"),
            }
            .with("diameter", number_text(d, "mm")),
        })
    }
}

impl AtEnd {
    /// The gland type there, if there is one.
    pub fn gland(&self) -> Option<&StyleRef> {
        match self {
            AtEnd::Picked(id) | AtEnd::Chosen(id) => Some(id),
            AtEnd::None | AtEnd::NotChosen(_) => None,
        }
    }
}

/// What the end `side` of cable `k` needs of a gland.
pub fn needs(doc: &Document, k: CableId, side: Side) -> Needs {
    let inside = doc.cables().get(&k).is_some_and(|c| side.plan(&c.ends).shield_inside);
    Needs { diameter: outer_diameter(doc, k), shielded: overall_shield(doc, k) && !inside, armoured: armoured(doc, k) }
}

/// Whether cable `k` has an overall shield, which a gland can connect.
pub fn overall_shield(doc: &Document, k: CableId) -> bool {
    shield(doc, k).is_some_and(|(s, _)| matches!(s, Shield::Overall | Shield::OverallAndPairs))
}

fn takes(doc: &Document, id: &StyleRef) -> Takes {
    let mm = |key| gland::text(doc, id, key).and_then(|t| crate::styles::cable::outer_diameter(&t));
    let flag = |key| gland::text(doc, id, key).and_then(|t| ecad_model::naming::words::flag(&t)).unwrap_or(false);
    Takes { from: mm(gland::DIAMETER_FROM), to: mm(gland::DIAMETER_TO), shielded: flag(gland::FOR_SHIELDED), armoured: flag(gland::FOR_ARMOURED) }
}

/// The gland at `side` of cable `k`; `None` for no such cable. A picked type the project no longer has counts as not
/// picked.
pub fn at(doc: &Document, k: CableId, side: Side) -> Option<AtEnd> {
    let picked = &side.plan(&doc.cables().get(&k)?.ends).gland;
    Some(match picked {
        EndGland::None => AtEnd::None,
        EndGland::Type(id) if ecad_model::registry::styles::exists(doc, &CATALOGUE, id) => AtEnd::Picked(id.clone()),
        EndGland::Type(_) | EndGland::Chosen => match choose(doc, needs(doc, k, side)) {
            Ok(id) => AtEnd::Chosen(id),
            Err(why) => AtEnd::NotChosen(why),
        },
    })
}

/// The gland type the rule gives for `needs`.
fn choose(doc: &Document, needs: Needs) -> Result<StyleRef, NotChosen> {
    let ranges: Vec<(StyleRef, Takes, f64, f64)> = ecad_model::registry::styles::ids(doc, &CATALOGUE)
        .into_iter()
        .filter_map(|id| {
            let t = takes(doc, &id);
            let (from, to) = (t.from?, t.to?);
            Some((id, t, from, to))
        })
        .collect();
    if ranges.is_empty() {
        return Err(NotChosen::NoRanges);
    }
    let d = needs.diameter.ok_or(NotChosen::NoDiameter)?;
    let mut best: Option<((bool, f64, f64, String), StyleRef)> = None;
    for (id, t, from, to) in ranges {
        if !(from..=to).contains(&d) || (t.shielded, t.armoured) != (needs.shielded, needs.armoured) {
            continue;
        }
        let key = (!part(doc, &id).is_bought(), to, from, name(doc, &id));
        if best.as_ref().is_none_or(|(b, _)| key.partial_cmp(b).is_some_and(std::cmp::Ordering::is_lt)) {
            best = Some((key, id));
        }
    }
    best.map(|(_, id)| id).ok_or(NotChosen::NoneSuits(needs, d))
}

/// Gland type `id`'s name (`M20`).
pub fn name(doc: &Document, id: &StyleRef) -> String {
    ecad_model::registry::styles::name(doc, &CATALOGUE, id)
}

/// Gland type `id`'s size, else its name: what a list or a drawing shows.
pub fn size(doc: &Document, id: &StyleRef) -> String {
    gland::text(doc, id, gland::SIZE).unwrap_or_else(|| name(doc, id))
}

/// The size of the gland at `side` of cable `k`, when it has one.
pub fn size_at(doc: &Document, k: CableId, side: Side) -> Option<String> {
    at(doc, k, side)?.gland().map(|id| size(doc, id))
}

/// Gland type `id`'s part.
pub fn part(doc: &Document, id: &StyleRef) -> PartLine {
    let mut part = crate::styles::part_line(|key| gland::text(doc, id, key));
    let consumable = || gland::text(doc, id, gland::CONSUMABLE).and_then(|v| ecad_model::naming::words::flag(&v));
    if part.on_bom != Some(OnBom::LeftOut) && consumable() == Some(true) {
        part.on_bom = Some(OnBom::Consumables);
    }
    part
}

/// What a gland of type `id` is on the BOM when its part has no description: `Cable gland M20, 9–13 mm`.
pub(crate) fn bom_words(doc: &Document, id: &StyleRef) -> Sentence {
    let t = takes(doc, id);
    let takes = match (t.from, t.to) {
        (Some(a), Some(b)) => format!(", {}–{}", number_text(a, ""), number_text(b, "mm")),
        _ => String::new(),
    };
    Sentence::new("Cable gland {size}").with("size", format!("{}{takes}", size(doc, id)))
}

/// Why the gland picked at `side` of cable `k` does not suit it, one sentence per reason; none for a gland that suits,
/// one chosen by the rule, or an end without one.
pub fn unsuited(doc: &Document, k: CableId, side: Side) -> Vec<Sentence> {
    let Some(AtEnd::Picked(id)) = at(doc, k, side) else { return Vec::new() };
    let (n, t) = (needs(doc, k, side), takes(doc, &id));
    let mut out = Vec::new();
    if n.shielded && !t.shielded {
        out.push(Sentence::new("{name} is shielded, but gland {gland} at the {end} is not for shielded cable."));
    }
    if n.armoured && !t.armoured {
        out.push(Sentence::new("{name} is armoured, but gland {gland} at the {end} is not for armoured cable."));
    }
    if let Some(d) = n.diameter {
        let diameter = number_text(d, "mm");
        if let Some(from) = t.from.filter(|from| d < *from) {
            let s = Sentence::new("{name} is {diameter} thick: too thin for gland {gland} at the {end}, which takes {limit} or more.");
            out.push(s.with("diameter", diameter.clone()).with("limit", number_text(from, "mm")));
        }
        if let Some(to) = t.to.filter(|to| d > *to) {
            let s = Sentence::new("{name} is {diameter} thick: too thick for gland {gland} at the {end}, which takes {limit} or less.");
            out.push(s.with("diameter", diameter).with("limit", number_text(to, "mm")));
        }
    }
    let (title, gland) = (crate::cables::cable_title(doc, k), name(doc, &id));
    // The type is told by its ID, so a renamed one leaves the row ignored.
    out.into_iter()
        .map(|s| {
            s.with("name", Fill::own(title.clone())).with("gland", Fill::own(gland.clone())).with("end", Fill::Word(side.words())).also(id.text())
        })
        .collect()
}
