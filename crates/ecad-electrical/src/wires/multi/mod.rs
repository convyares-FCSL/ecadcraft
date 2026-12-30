//! Several parallel wires drawn in one go: how many, of which potentials, how far apart, and how they turn a corner.
//!
//! # Semantics
//! - The first wire takes the path a person clicks; the others run beside it, below it on a leg across and to its right on
//!   a leg up or down when the set starts in an empty place ([`lay`]).
//! - A set that starts or ends on a device's connection points, or on wires, takes those and the next ones in order, and
//!   their spacing ([`hold`]). Only a set between two empty places uses the spacing typed.
//! - How it runs round what is in its way is [`super::router`]'s, asked for the set as a whole ([`set`]).
//! - Which potential of the project each wire takes is worked out from the kinds and the order they are stored with
//!   ([`takes`]).
//! - What is drawn is ordinary wires, planned one after the other by [`super::joining::plan_wire`] ([`plan`]).
//!
//! Excludes: the tool and its strip (the engine's and the app's), and any check of what was drawn.

pub mod hold;
pub mod lay;
pub mod plan;
pub mod set;
pub mod takes;

use std::collections::BTreeSet;

use ecad_model::connectivity::wiring::PotentialKind;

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
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
    pub enum Wires {
        #[default]
        #[strum(serialize = "3P")]
        ThreePhase,
        #[strum(serialize = "1P")]
        OnePhase,
        #[strum(serialize = "DC")]
        Dc,
        /// Any number of wires, whose potentials are those of what they meet.
        Control,
    }
}

ecad_model::word_enum! {
    /// What one wire of a set is, in the order the wires are drawn.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub enum Conductor {
        #[strum(serialize = "L1")]
        L1,
        #[strum(serialize = "L2")]
        L2,
        #[strum(serialize = "L3")]
        L3,
        #[strum(serialize = "N")]
        N,
        #[strum(serialize = "PE")]
        Pe,
        #[strum(serialize = "+")]
        Plus,
        #[strum(serialize = "0")]
        Zero,
        #[strum(serialize = "-")]
        Minus,
    }
}

impl Conductor {
    /// The kind of potential it takes.
    pub fn kind(self) -> PotentialKind {
        match self {
            Conductor::L1 | Conductor::L2 | Conductor::L3 => PotentialKind::Phase,
            Conductor::N => PotentialKind::Neutral,
            Conductor::Pe => PotentialKind::Earth,
            Conductor::Plus => PotentialKind::DcPlus,
            Conductor::Zero => PotentialKind::Dc0V,
            Conductor::Minus => PotentialKind::DcMinus,
        }
    }

    /// The name a new potential for it starts with, where practice has one: that of a DC line is its voltage.
    pub fn usual_name(self) -> &'static str {
        match self {
            Conductor::Plus | Conductor::Minus => "",
            Conductor::Zero => "0V",
            ac => ecad_model::Word::word(ac),
        }
    }
}

impl Wires {
    /// The wires it can have, in the order they are drawn; none for [`Wires::Control`].
    pub fn conductors(self) -> &'static [Conductor] {
        use Conductor::{L1, L2, L3, Minus, N, Pe, Plus, Zero};
        match self {
            Wires::ThreePhase => &[L1, L2, L3, N, Pe],
            Wires::OnePhase => &[L1, L2, N, Pe],
            Wires::Dc => &[Plus, Zero, Minus],
            Wires::Control => &[],
        }
    }

    /// Those it has until others are chosen.
    pub fn usual(self) -> BTreeSet<Conductor> {
        use Conductor::{L1, L2, L3, N, Pe, Plus, Zero};
        let of: &[Conductor] = match self {
            Wires::ThreePhase => &[L1, L2, L3, Pe],
            Wires::OnePhase => &[L1, N, Pe],
            Wires::Dc => &[Plus, Zero],
            Wires::Control => &[],
        };
        of.iter().copied().collect()
    }
}
