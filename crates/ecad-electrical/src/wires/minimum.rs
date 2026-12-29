//! The smallest size a potential's panel wires have (**Minimum size** in the potentials table).
//!
//! # Semantics
//! - It is the row's own (`PotentialDef::smallest_size`), else what the default `wiring.minimum_sizes` ([`MINIMUM_SIZES`])
//!   gives a potential of that name, the project's or its standard's. Blank is no minimum.
//! - A panel wire whose size comes from its wire type is no smaller: the size is raised to the minimum
//!   ([`crate::styles::wire::WireDraws::draw`]). Nothing is stored on the wire, so it follows the minimum when that changes.
//! - A size typed on the wire, or among its own **Custom** values, is kept; a smaller one has a row in Checks
//!   ([`crate::checks::Kind::WireUnderMinimum`]).
//! - A wire of a net with no potential of its own goes by the potentials that feed it
//!   ([`crate::circuits::supply::feeding`]); of several minimums the largest.
//! - A cable core and a busbar's run have no minimum, nor has a wire with no size. A size in AWG is not compared.

use crate::circuits::paths::Paths;
use std::collections::BTreeMap;
use std::sync::{Mutex, PoisonError};

use ecad_model::connectivity::wiring::PotentialName;
use ecad_model::geometry::units::Mm2;
use ecad_model::objects::wire::WireSize;
use ecad_model::registry::Scope;
use ecad_model::{Document, NetKey, PotentialId, WireId};

use crate::defaults::wires::MINIMUM_SIZES;
use crate::error::CmdError;
use crate::styles::custom::On;

/// The word no minimum is stored as.
pub const NONE: &str = "none";

/// A typed smallest size, in mm² or AWG.
///
/// # Errors
/// It is no wire size, in words.
pub(crate) fn read(text: &str) -> Result<WireSize, CmdError> {
    WireSize::parse(text)
        .ok_or_else(|| CmdError::refused("A size is a cross-section from 0.05 to 1000 mm\u{b2}, such as 0.75, or a gauge, such as 18 AWG."))
}

/// A typed colour of a potential's wires.
///
/// # Errors
/// It is no list of wire colours, in words.
pub(crate) fn read_colour(text: &str) -> Result<ecad_model::objects::wire::Colours, CmdError> {
    ecad_model::objects::wire::Colours::parse(text).ok_or_else(|| CmdError::refused(format!("{text:?} is no wire colour, such as BU or GN/YE.")))
}

/// A minimum size of the default's list: `none` is no minimum.
fn read_mm2(text: &str) -> Result<Option<Mm2>, CmdError> {
    if text.trim().eq_ignore_ascii_case(NONE) {
        return Ok(None);
    }
    let size = WireSize::parse(text).and_then(WireSize::mm2);
    size.map(|x| Some(Mm2(x))).ok_or_else(|| CmdError::refused("Minimum size is a cross-section from 0.05 to 1000 mm\u{b2}, such as `0.75`."))
}

/// The minimum sizes by potential name of a default's text, `24V = 0.75, L1 = 1.5`; `none` is an empty list.
///
/// # Errors
/// The first part that does not read, in words.
pub(crate) fn read_list(text: &str) -> Result<Vec<(PotentialName, Mm2)>, CmdError> {
    if text.trim().eq_ignore_ascii_case(NONE) {
        return Ok(Vec::new());
    }
    let mut out: Vec<(PotentialName, Mm2)> = Vec::new();
    for part in text.split(',') {
        let bad = || CmdError::refused(format!("'{}' is not a potential and its minimum size in mm\u{b2}, such as `24V = 0.75`.", part.trim()));
        let (name, size) = part.rsplit_once('=').ok_or_else(bad)?;
        let name: PotentialName = name.trim().parse().map_err(|_| bad())?;
        let size = read_mm2(size)?.ok_or_else(bad)?;
        if out.iter().any(|(n, _)| n.as_str().eq_ignore_ascii_case(name.as_str())) {
            return Err(CmdError::refused(format!("Potential {name} is listed twice.")));
        }
        out.push((name, size));
    }
    Ok(out)
}

/// The text a typed list of minimum sizes is stored as.
///
/// # Errors
/// As [`read_list`].
pub(crate) fn stored_list(text: &str) -> Result<String, CmdError> {
    let all: Vec<String> = read_list(text)?.iter().map(|(name, size)| format!("{name} = {}", size.0)).collect();
    Ok(if all.is_empty() { NONE.to_string() } else { all.join(", ") })
}

/// What the default gives each potential of the table with no minimum of its own.
pub(crate) fn from_default(doc: &Document) -> BTreeMap<PotentialId, Mm2> {
    let r = ecad_model::registry::resolve(doc, &MINIMUM_SIZES, Scope::project());
    let named = read_list(&r.text()).unwrap_or_default();
    let of = |name: &PotentialName| named.iter().find(|(n, _)| n.as_str().eq_ignore_ascii_case(name.as_str())).map(|(_, size)| *size);
    let blank = doc.settings().wiring.potentials.iter().filter(|p| p.smallest_size.is_none());
    blank.filter_map(|p| Some((p.id, of(&p.name)?))).collect()
}

/// A net's minimum size, and the potential whose it is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Minimum {
    pub size: Mm2,
    pub potential: PotentialId,
}

/// The minimum sizes of one document state, each net's worked out once.
#[derive(Debug, Default)]
pub(crate) struct Minimums {
    of: BTreeMap<PotentialId, Mm2>,
    nets: Mutex<BTreeMap<NetKey, Option<Minimum>>>,
}

impl Minimums {
    pub(crate) fn new(doc: &Document) -> Minimums {
        let mut of = from_default(doc);
        of.extend(doc.settings().wiring.potentials.iter().filter_map(|p| Some((p.id, Mm2(p.smallest_size?.mm2()?)))));
        Minimums { of, nets: Mutex::default() }
    }

    /// Whether any potential has one.
    pub(crate) fn any(&self) -> bool {
        !self.of.is_empty()
    }

    /// The largest minimum among `potentials`.
    pub(crate) fn largest(&self, potentials: impl IntoIterator<Item = PotentialId>) -> Option<Minimum> {
        let all = potentials.into_iter().filter_map(|potential| Some(Minimum { size: *self.of.get(&potential)?, potential }));
        all.max_by(|a, b| a.size.0.total_cmp(&b.size.0))
    }

    fn kept(&self) -> std::sync::MutexGuard<'_, BTreeMap<NetKey, Option<Minimum>>> {
        self.nets.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The minimum size of the panel wires of net `n`.
    pub(crate) fn of_net(&self, doc: &Document, n: NetKey) -> Option<Minimum> {
        if !self.any() {
            return None;
        }
        if let Some(known) = self.kept().get(&n) {
            return *known;
        }
        let found = self.largest(crate::circuits::supply::feeding(&Paths::new(doc), n).0);
        self.kept().insert(n, found);
        found
    }
}

/// Whether wire `w` is one a minimum size is for: not a cable's core, nor a busbar's run.
pub(crate) fn applies(doc: &Document, w: WireId) -> bool {
    crate::circuits::circuit::is_panel_wire(doc, w) && doc.wires().get(&w).is_some_and(|x| x.busbar.is_none())
}

/// The size typed for wire `w` alone: its own, else that of its **Custom** values.
pub(crate) fn typed(doc: &Document, w: WireId) -> Option<WireSize> {
    doc.wires().get(&w)?.size.or_else(|| {
        let id = On::Wire(w).values(doc)?;
        WireSize::parse(&ecad_model::registry::styles::field_of(doc, &crate::styles::wire::CATALOGUE, &id, "size", None)?.text())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_list_of_minimum_sizes_reads_and_is_stored_one_way() {
        assert_eq!(stored_list("24v=0,75 mm2").ok(), None, "a comma parts two potentials");
        assert_eq!(stored_list(" 24V=0.75 mm2 ,L1 =1.50").ok().as_deref(), Some("24V = 0.75, L1 = 1.5"));
        assert_eq!(stored_list("None").ok().as_deref(), Some("none"));
        for bad in ["24V", "24V = thick", "24V = 18 AWG", "= 1", "24V = 1, 24v = 2", "24V = none", ""] {
            assert!(read_list(bad).is_err(), "{bad}");
        }
    }
}
