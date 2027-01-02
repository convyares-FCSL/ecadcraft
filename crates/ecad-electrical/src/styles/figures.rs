//! The figures of a wire, the one place every calculation and check reads them from.
//!
//! # Semantics
//! - A wire's figures are those of its size in its wire type ([`super::wire::size_line`]); the temperatures, and whether the amps
//!   are continuous, are the type's.
//! - A cable's core has the size its cable gives it, or its own ([`super::cable::core_size`]), and no other figure here: a cable's
//!   amps are its cable type's, and its resistance the rating table's.
//! - A figure nobody gave is `None`, never one worked out or taken from another size. [`Figures::unsaid`] says which one
//!   is missing.
//!
//! This module reads the document; it changes nothing.

use ecad_model::objects::parts::PartLine;
use ecad_model::objects::styles::wire::AmpsAre;
use ecad_model::objects::styles::wire_sizes::SizeLine;
use ecad_model::objects::wire::WireSize;
use ecad_model::{Document, StyleRef, WireId, Word as _};

use super::wire::{CATALOGUE, WireDraw, WireDraws, gives_amps, size_line, size_lines};

/// What a wire type leaves unsaid, for which its wires have no rated current though it gives amps.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Unsaid {
    /// It has no amps for the size.
    Amps,
    /// Its amps are peak amps.
    Continuous,
    /// Whether its amps are continuous.
    AmpsAre,
    /// The temperature its amps are for.
    RatedAt,
    /// The highest temperature of its conductor.
    MaxTemperature,
}

/// The figures of one wire or core.
#[derive(Debug, Clone, Default)]
pub(crate) struct Figures {
    pub wire_type: Option<StyleRef>,
    pub size: Option<WireSize>,
    /// The temperature the amps are for (°C).
    pub rated_at: Option<f64>,
    /// The highest temperature of the conductor (°C).
    pub max_temperature: Option<f64>,
    amps_are: Option<AmpsAre>,
    line: Option<SizeLine>,
}

/// The size of wire or core `w`: a wire's as it is drawn, a core's as its cable has it.
pub(crate) fn size_of(doc: &Document, draws: &WireDraws, w: WireId) -> Option<WireSize> {
    if ecad_model::connectivity::wiring::is_core(doc, w) {
        return super::cable::size_of_core_on(doc, w);
    }
    draws.draw(doc, w).cross_section.map(|(s, _)| s)
}

impl Figures {
    /// Those of a wire of `size` in wire type `id`.
    pub(crate) fn new(doc: &Document, id: Option<&StyleRef>, size: Option<WireSize>) -> Self {
        let field = |key: &str| id.and_then(|id| ecad_model::registry::styles::field_of(doc, &CATALOGUE, id, key, None));
        let number = |key: &str| field(key).filter(|r| !r.text().is_empty()).map(|r| r.number());
        Figures {
            wire_type: id.cloned(),
            size,
            rated_at: number("rated_at"),
            max_temperature: number("max_temperature"),
            amps_are: field("amps_are").and_then(|r| AmpsAre::parse(&r.text())),
            line: id.zip(size).and_then(|(id, size)| size_line(doc, id, size)),
        }
    }

    /// Those of a wire drawn as `draw`.
    pub(crate) fn of_draw(doc: &Document, draw: &WireDraw) -> Self {
        Figures::new(doc, draw.wire_type.as_ref(), draw.cross_section.map(|(s, _)| s))
    }

    /// Those of wire `w`; of a cable's core its size alone.
    pub(crate) fn of(doc: &Document, draws: &WireDraws, w: WireId) -> Self {
        if ecad_model::connectivity::wiring::is_core(doc, w) {
            return Figures { size: size_of(doc, draws, w), ..Figures::default() };
        }
        Figures::of_draw(doc, &draws.draw(doc, w))
    }

    /// The area of its size in mm² ([`WireSize::area`]): `None` for a gauge.
    pub(crate) fn area(&self) -> Option<f64> {
        self.size.and_then(WireSize::area)
    }

    /// The amps of its size, whatever they are given for.
    pub(crate) fn amps(&self) -> Option<f64> {
        self.line.as_ref()?.amps.map(|a| a.0)
    }

    /// The amps it carries all the time, at [`Figures::rated_at`]; `None` when its type gives peak amps or does not say.
    pub(crate) fn continuous_amps(&self) -> Option<f64> {
        self.amps().filter(|_| self.amps_are == Some(AmpsAre::Continuous))
    }

    /// The first figure its type leaves unsaid of those a rated current needs; `None` when all are there, when the wire has no
    /// size, and when its type gives no amps to any size.
    pub(crate) fn unsaid(&self, doc: &Document) -> Option<Unsaid> {
        let unsaid = match (self.amps(), self.amps_are) {
            (None, _) => Unsaid::Amps,
            (_, Some(AmpsAre::Peak)) => Unsaid::Continuous,
            (_, None) => Unsaid::AmpsAre,
            _ if self.rated_at.is_none() => Unsaid::RatedAt,
            _ if self.max_temperature.is_none() => Unsaid::MaxTemperature,
            _ => return None,
        };
        let id = self.size.and(self.wire_type.as_ref())?;
        gives_amps(doc, id).then_some(unsaid)
    }

    /// The resistance of its size at 20 °C (Ω/km).
    pub(crate) fn resistance(&self) -> Option<f64> {
        self.line.as_ref()?.resistance.map(|r| r.0)
    }

    /// The ferrule its size is ended with.
    pub(crate) fn ferrule(&self) -> Option<&PartLine> {
        self.line.as_ref()?.ferrule.as_ref()
    }

    /// The smallest larger size of its type whose amps are `enough`.
    pub(crate) fn larger_that_carries(&self, doc: &Document, enough: impl Fn(f64) -> bool) -> Option<WireSize> {
        let (id, size) = (self.wire_type.as_ref()?, self.size?);
        let larger = size_lines(doc, id).into_iter().filter(|l| size.thinner_than(&l.size) == Some(true));
        larger.into_iter().find(|l| l.amps.is_some_and(|a| enough(a.0))).map(|l| l.size)
    }
}

/// The sizes in mm² of wire type `id` that have a resistance, each with it (Ω/km at 20 °C).
pub(crate) fn resistances(doc: &Document, id: &StyleRef) -> Vec<(f64, f64)> {
    size_lines(doc, id).into_iter().filter_map(|l| Some((l.size.mm2()?, l.resistance?.0))).collect()
}
