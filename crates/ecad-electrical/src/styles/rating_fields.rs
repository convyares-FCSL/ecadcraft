//! The rating fields of wire types and cable types, and what their records may not say together. Wire types take the five
//! rating fields, cable types all of them.
//!
//! Each catalogue that lists one of these holds its own copy in its static `FIELDS`, whose slot is filled once there; the constants
//! themselves are never read directly.
#![allow(clippy::declare_interior_mutable_const, reason = "copied into each catalogue's static field list")]

use ecad_model::objects::styles::wire::{ConductorClass, Material};
use ecad_model::registry::Kind;
use ecad_model::registry::data::Slot;
use ecad_model::registry::styles::Field;

use crate::styles::wire;

fn is_current(s: &str) -> bool {
    crate::devices::ratings::parse::current(s).is_some()
}

pub(crate) const RATED_CURRENT: Field = Field {
    key: "rated_current",
    label: "Rated current (A)",
    kind: Kind::Parsed { max_chars: 32, parse: is_current },
    slot: Slot::new(&crate::defaults::data::DATA),
    over: None,
};
pub(crate) const RATED_AT: Field = Field {
    key: "rated_at",
    label: "Rated at (\u{b0}C)",
    kind: Kind::Number { min: -40.0, max: 90.0 },
    slot: Slot::new(&crate::defaults::data::DATA),
    over: None,
};
pub(crate) const MAX_TEMPERATURE: Field = Field {
    key: "max_temperature",
    label: "Max conductor temperature (\u{b0}C)",
    kind: Kind::Number { min: 50.0, max: 250.0 },
    slot: Slot::new(&crate::defaults::data::DATA),
    over: None,
};
pub(crate) const MATERIAL: Field = Field {
    key: "material",
    label: "Material",
    kind: Kind::Choice(<Material as ecad_model::Word>::WORDS),
    slot: Slot::new(&crate::defaults::data::DATA),
    over: None,
};
pub(crate) const CONDUCTOR_CLASS: Field = Field {
    key: "conductor_class",
    label: "Conductor class",
    kind: Kind::Choice(<ConductorClass as ecad_model::Word>::WORDS),
    slot: Slot::new(&crate::defaults::data::DATA),
    over: None,
};

/// A refusal of a wire type or cable type record whose reference temperature is not below its
/// maximum; `None` for every other record.
pub(crate) fn check_style(catalogue: ecad_model::StyleCatalogue, r: &ecad_model::objects::styles::StyleRecord) -> Option<String> {
    if catalogue != wire::CATALOGUE.catalogue && catalogue != ecad_model::StyleCatalogue::Cable {
        return None;
    }
    let rating = match &r.body {
        ecad_model::objects::styles::StyleBody::Wire(w) => &w.rating,
        ecad_model::objects::styles::StyleBody::Cable(c) => &c.rating,
        _ => return None,
    };
    let (at, max) = (rating.rated_at.map_or(30.0, |c| c.0), rating.max_temperature.map_or(70.0, |c| c.0));
    (at >= max).then(|| {
        format!(
            "Rated at {} \u{b0}C is not below the conductor's {} \u{b0}C.",
            crate::devices::ratings::dataset::fmt_num(at),
            crate::devices::ratings::dataset::fmt_num(max)
        )
    })
}
