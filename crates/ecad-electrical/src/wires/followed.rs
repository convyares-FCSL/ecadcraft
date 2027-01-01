//! How many wires follow when a potential's wire changes: what a person is asked before the change, and what the command
//! that makes it answers.
//!
//! # Semantics
//! - The wires are those that take from the potential ([`super::given`]), past its breakers, fuses and contacts too. Each is
//!   read as it is drawn ([`WireDraws::draw`]) before the change and after it, so a wire is counted when it does change.
//! - A wire with one of the changed parts set by hand keeps that part. A cable core takes only the look of the line.
//! - Two potentials merged: the wires of the one that goes are counted too, by what they had.
//!
//! # Cost
//! The wires of the potentials that change. A change that also moves what feeds a net reads every wire, as the change itself
//! does.

use std::collections::{BTreeMap, BTreeSet};

use ecad_model::objects::styles::wire::LineLook;
use ecad_model::objects::wire::WireSize;
use ecad_model::{Document, PageId, PotentialId, ProjectSettings, StyleRef, WireId};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::given::Given;
use crate::styles::wire::{CATALOGUE, WireDraw, WireDraws, WireFrom};

/// The commands whose edit may change a potential's wire: each answers with [`PotentialRewired`].
pub const COMMANDS: [&str; 3] = ["wiresettings", "renamepotential", "deletestyle"];

ecad_model::word_enum! {
    /// A part of a potential's wire.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum WirePart {
        /// Its wire type.
        WireType,
        /// Its colour.
        Colour,
        /// Its size.
        Size,
        /// How its line is drawn: thickness, dashes, black or colour, and labels.
        Look,
    }
}

/// One part of a potential's wire that changed.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct PartChange {
    /// Which.
    pub part: WirePart,
    /// What it was, as shown (none: blank, or the look of the line).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    /// What it is now, as shown (none: blank, or the look of the line).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<String>,
}

/// What a change of a potential's wire does to the wires that take it.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct PotentialRewired {
    /// The potential the wires had.
    pub potential: String,
    /// What changed of its wire.
    pub changes: Vec<PartChange>,
    /// How many wires change, those past a breaker, a fuse or a contact too.
    pub wires: usize,
    /// How many pages they are drawn on.
    pub pages: usize,
    /// How many wires have one of the changed parts set by hand, and keep it.
    pub by_hand: usize,
}

/// What a potential says of its wire, as shown.
#[derive(Debug, Clone, PartialEq)]
struct Row {
    name: String,
    wire_type: Option<(StyleRef, String)>,
    colour: Option<String>,
    size: Option<WireSize>,
    look: LineLook,
}

impl Row {
    fn all(doc: &Document) -> BTreeMap<PotentialId, Row> {
        let wiring = &doc.settings().wiring;
        let colours = doc.colour_writer();
        let row = |p: &ecad_model::connectivity::wiring::PotentialDef| Row {
            name: p.name.to_string(),
            wire_type: p.wire_type.clone().map(|id| (id.clone(), ecad_model::registry::styles::name(doc, &CATALOGUE, &id))),
            colour: p.colours.as_ref().map(|c| colours.write(c)),
            size: p.smallest_size,
            look: p.look.clone(),
        };
        wiring.potentials.iter().map(|p| (p.id, row(p))).collect()
    }
}

/// The parts that differ from `was` to `now`; none of the two is a net with no potential.
fn changes(was: Option<&Row>, now: Option<&Row>) -> Vec<PartChange> {
    let mut out = Vec::new();
    let mut part = |part, from: Option<String>, to: Option<String>| {
        if from != to {
            out.push(PartChange { part, from, to });
        }
    };
    let name = |r: Option<&Row>| r.and_then(|r| r.wire_type.as_ref()).map(|(_, name)| name.clone());
    part(WirePart::WireType, name(was), name(now));
    part(WirePart::Colour, was.and_then(|r| r.colour.clone()), now.and_then(|r| r.colour.clone()));
    let size = |r: Option<&Row>| r.and_then(|r| r.size).map(|s| s.shown());
    part(WirePart::Size, size(was), size(now));
    let none = LineLook::default();
    if was.map_or(&none, |r| &r.look) != now.map_or(&none, |r| &r.look) {
        out.push(PartChange { part: WirePart::Look, from: None, to: None });
    }
    out
}

/// The wires a change of the potentials' wires reaches, as they are before it.
#[derive(Debug)]
pub(crate) struct Before {
    /// What feeds each net stays as it is: only what a potential says of its wire changes.
    fed_alike: bool,
    rows: BTreeMap<PotentialId, Row>,
    wires: BTreeMap<WireId, (Option<WireFrom>, WireDraw)>,
}

/// What wires of `doc` take from the potentials `from` names.
fn draws(doc: &Document, from: impl IntoIterator<Item = (WireId, Option<WireFrom>)>) -> WireDraws {
    let conn = doc.connectivity();
    WireDraws::of(doc, from.into_iter().filter_map(|(w, from)| Some((conn.net_of_conductor(w)?, from))).collect())
}

impl Given {
    /// The wires of `doc` that the potentials' wires in `after` reach; `None` when no potential with wires has another wire.
    pub(crate) fn before(&self, doc: &Document, after: &ProjectSettings) -> Option<Before> {
        let settings = doc.settings();
        let other = |p: &&ecad_model::connectivity::wiring::PotentialDef| {
            after
                .wiring
                .by_id(p.id)
                .is_none_or(|a| (&a.wire_type, &a.colours, a.smallest_size, &a.look) != (&p.wire_type, &p.colours, p.smallest_size, &p.look))
        };
        let taking = settings.wiring.potentials.iter().filter(other).filter_map(|p| self.takers(p.id));
        let reached: BTreeSet<WireId> = taking.flatten().copied().collect();
        if reached.is_empty() {
            return None;
        }
        let fed_alike = settings.rewired(after).is_some();
        let reached = if fed_alike { reached } else { doc.wires().keys().copied().collect() };
        let draws = draws(doc, reached.iter().map(|w| (*w, self.from(*w))));
        let wires = reached.into_iter().map(|w| (w, (self.from(w), draws.draw(doc, w)))).collect();
        Some(Before { fed_alike, rows: Row::all(doc), wires })
    }
}

impl Before {
    /// How many wires were read.
    pub(crate) fn wires(&self) -> usize {
        self.wires.len()
    }

    /// What the change did, `doc` being the project after it: a line for each potential with a wire that changed.
    pub(crate) fn rewired(self, doc: &Document) -> Vec<PotentialRewired> {
        let draws = if self.fed_alike { draws(doc, self.wires.iter().map(|(w, (from, _))| (*w, *from))) } else { WireDraws::new(doc) };
        let now = Row::all(doc);
        #[derive(Default)]
        struct Found {
            changes: Vec<PartChange>,
            wires: usize,
            pages: BTreeSet<PageId>,
            by_hand: usize,
        }
        let mut found: BTreeMap<(Option<PotentialId>, Option<PotentialId>), Found> = BTreeMap::new();
        for (w, (from, was)) in self.wires.into_iter().filter(|(w, _)| doc.wires().contains_key(w)) {
            let to = if self.fed_alike { from } else { draws.given(doc, w) };
            let key = (from.and_then(WireFrom::potential), to.and_then(WireFrom::potential));
            let f = found.entry(key).or_insert_with(|| Found {
                changes: changes(key.0.and_then(|p| self.rows.get(&p)), key.1.and_then(|p| now.get(&p))),
                ..Found::default()
            });
            let is = draws.draw(doc, w);
            if !same(&was, &is) {
                f.wires += 1;
                f.pages.extend(super::routes::wire_pages(doc, w));
            }
            let core = !doc.cables_of(w).is_empty();
            f.by_hand += usize::from(!core && f.changes.iter().any(|c| held(c.part, &was, &is)));
        }
        let said = |((was, is), f): ((Option<PotentialId>, Option<PotentialId>), Found)| {
            let row = was.and_then(|p| self.rows.get(&p)).or_else(|| is.and_then(|p| now.get(&p)))?;
            let (potential, pages) = (row.name.clone(), f.pages.len());
            Some(PotentialRewired { potential, changes: f.changes, wires: f.wires, pages, by_hand: f.by_hand })
        };
        found.into_iter().filter(|(_, f)| f.wires > 0).filter_map(said).collect()
    }
}

/// Whether a wire drawn `was` and one drawn `is` are of one type, colour, size and look, wherever each comes from.
fn same(was: &WireDraw, is: &WireDraw) -> bool {
    let colour = |d: &WireDraw| d.colour.as_ref().map(|(c, _)| c.clone());
    let look = |d: &WireDraw| (d.line_colour, d.line_type, d.line_weight, d.label_form);
    was.wire_type == is.wire_type
        && colour(was) == colour(is)
        && was.cross_section.map(|(s, _)| s) == is.cross_section.map(|(s, _)| s)
        && look(was) == look(is)
        && was.label_rule == is.label_rule
}

/// Whether part `part` is set by hand on a wire drawn `was`, and stays as it was in `is`.
fn held(part: WirePart, was: &WireDraw, is: &WireDraw) -> bool {
    let hand = Some(WireFrom::Hand);
    match part {
        WirePart::WireType => was.from == hand && was.wire_type == is.wire_type,
        WirePart::Colour => is.colour.as_ref().map(|(_, from)| *from) == hand,
        WirePart::Size => is.cross_section.map(|(_, from)| from) == hand,
        WirePart::Look => false,
    }
}
