//! Several parallel wires drawn in one go: how many, of which potentials, how far apart, and how they turn a corner.
//!
//! # Semantics
//! - The first wire takes the path a person clicks; the others run beside it, below it on a leg across and to its right on
//!   a leg up or down when the set starts in an empty place ([`lay`]).
//! - A set that starts or ends on a device's connection points, or on wires, takes those and the next ones in order, and
//!   their spacing ([`hold`]). Only a set between two empty places uses the spacing typed.
//! - How it runs round what is in its way is [`super::router`]'s, asked for the set as a whole ([`set`]).
//! - What is drawn is ordinary wires, planned one after the other by [`super::joining::plan_wire`] ([`plan`]).
//!
//! Excludes: the tool and its strip (the engine's and the app's), and any check of what was drawn.

pub mod hold;
pub mod lay;
pub mod plan;
pub mod set;

use std::collections::BTreeMap;

use ecad_model::Document;
use ecad_model::connectivity::potential_names::said_by;
use ecad_model::connectivity::supply::Supply;
use ecad_model::connectivity::wiring::{PotentialDef, PotentialKind};

pub use hold::{Hold, Met};
pub use set::Set;

/// The most wires in one set.
pub const MAX_WIRES: usize = 64;
/// The step of the spacing and of the places a set turns at, in millimetres: the page's grid and snap are multiples of it.
pub const STEP_MM: f64 = 2.5;

ecad_model::word_enum! {
    /// How a set turns a corner.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
    pub enum Turn {
        /// Like lanes round a bend: the outside wire stays outside and none cross.
        #[default]
        Lanes,
        /// The first wire is on the left, or on top, after the corner too: where it was not, the wires cross in the corner.
        FirstStays,
    }
}

impl Turn {
    pub fn other(self) -> Turn {
        match self {
            Turn::Lanes => Turn::FirstStays,
            Turn::FirstStays => Turn::Lanes,
        }
    }
}

ecad_model::word_enum! {
    /// Which wires a set has.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
    pub enum Wires {
        #[default]
        #[strum(serialize = "3P")]
        ThreePhase,
        #[strum(serialize = "3P+N")]
        ThreePhaseN,
        #[strum(serialize = "3P+N+PE")]
        ThreePhaseNPe,
        #[strum(serialize = "1P+N")]
        OnePhaseN,
        #[strum(serialize = "1P+N+PE")]
        OnePhaseNPe,
        #[strum(serialize = "DC")]
        Dc,
        /// Any number of wires, whose potentials are those of what they meet.
        Other,
    }
}

ecad_model::word_enum! {
    /// One of the potentials a set is made of.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub enum Part {
        /// The three lines of one three-phase supply.
        Phases,
        /// One line.
        Phase,
        Neutral,
        Earth,
        Plus,
        Minus,
    }
}

/// Which potential was chosen for a part, where the project has several: by the first wire's name.
pub type Chosen = BTreeMap<Part, String>;

impl Wires {
    /// What it is made of, in the order the wires are drawn; empty for [`Wires::Other`].
    pub fn parts(self) -> &'static [Part] {
        match self {
            Wires::ThreePhase => &[Part::Phases],
            Wires::ThreePhaseN => &[Part::Phases, Part::Neutral],
            Wires::ThreePhaseNPe => &[Part::Phases, Part::Neutral, Part::Earth],
            Wires::OnePhaseN => &[Part::Phase, Part::Neutral],
            Wires::OnePhaseNPe => &[Part::Phase, Part::Neutral, Part::Earth],
            Wires::Dc => &[Part::Plus, Part::Minus],
            Wires::Other => &[],
        }
    }

    /// How many wires it is; `other` for [`Wires::Other`].
    pub fn count(self, other: usize) -> usize {
        match self {
            Wires::Other => other.clamp(2, MAX_WIRES),
            named => named.parts().iter().map(|p| p.wires()).sum(),
        }
    }

    /// The potentials picked for the parts the project has several of, as they are read; empty when nothing was picked.
    pub fn picked(self, doc: &Document, chosen: &Chosen) -> Vec<String> {
        let one = |part: &Part| {
            let first = chosen.get(part)?;
            let offers = part.offers(doc);
            let of = offers.iter().find(|o| o.first() == Some(first)).filter(|_| offers.len() > 1)?;
            Some(of.join(" "))
        };
        self.parts().iter().filter_map(one).collect()
    }

    /// Each wire's potential, in order: `None` for one the project has no potential for, and for every wire of
    /// [`Wires::Other`].
    ///
    /// # Errors
    /// The first part the project has several potentials for with none of them in `chosen`.
    pub fn potentials(self, doc: &Document, other: usize, chosen: &Chosen) -> Result<Vec<Option<String>>, Part> {
        let mut out: Vec<Option<String>> = Vec::new();
        for part in self.parts() {
            let mut offers = part.offers(doc);
            // The neutral of the same supply as the lines: 1N beside 1L1.
            if *part == Part::Neutral
                && offers.len() > 1
                && let Some(stem) =
                    out.first().and_then(|x| x.as_deref()).map(|l| l.trim_end_matches(|c: char| c.is_ascii_digit()).trim_end_matches('L'))
                && let Some(same) = offers.iter().find(|o| o.first().is_some_and(|n| n.strip_suffix('N') == Some(stem))).cloned()
            {
                offers = vec![same];
            }
            let of = match (offers.as_slice(), chosen.get(part)) {
                ([], _) => vec![None; part.wires()],
                ([one], _) => one.iter().cloned().map(Some).collect(),
                (many, was) => match many.iter().find(|o| was.is_some_and(|w| o.first() == Some(w))) {
                    Some(o) => o.iter().cloned().map(Some).collect(),
                    None => return Err(*part),
                },
            };
            out.extend(of);
        }
        if self == Wires::Other {
            out = vec![None; self.count(other)];
        }
        Ok(out)
    }
}

impl Part {
    fn wires(self) -> usize {
        if self == Part::Phases { 3 } else { 1 }
    }

    /// The project's potentials that may be this, in the table's order: each as the names of its wires.
    pub fn offers(self, doc: &Document) -> Vec<Vec<String>> {
        let rows = &doc.settings().wiring.potentials;
        let kind = |p: &PotentialDef| p.kind.or_else(|| said_by(p.name.as_str()).kind);
        let dc = |p: &PotentialDef| matches!(p.supply.or_else(|| said_by(p.name.as_str()).supply), Some(Supply::Dc { .. }));
        // A return is a neutral or the negative side of a DC supply; its name says which (N, 1N; 0V, M).
        let neutral = |p: &PotentialDef| p.name.as_str().to_uppercase().ends_with('N');
        if self == Part::Phases {
            let row = |name: String| doc.settings().wiring.potential(&name).map(|p| p.name.to_string());
            return rows
                .iter()
                .filter_map(|p| {
                    let stem = p.name.as_str().strip_suffix('1').filter(|s| s.to_uppercase().ends_with('L'))?;
                    Some(vec![p.name.to_string(), row(format!("{stem}2"))?, row(format!("{stem}3"))?])
                })
                .collect();
        }
        let is = |p: &&PotentialDef| match self {
            Part::Phases => false,
            Part::Phase => kind(p) == Some(PotentialKind::Line) && !dc(p),
            Part::Neutral => kind(p) == Some(PotentialKind::Return) && neutral(p),
            Part::Earth => kind(p) == Some(PotentialKind::Earth),
            Part::Plus => kind(p) == Some(PotentialKind::Line) && dc(p),
            Part::Minus => kind(p) == Some(PotentialKind::Return) && !neutral(p),
        };
        rows.iter().filter(is).map(|p| vec![p.name.to_string()]).collect()
    }
}
