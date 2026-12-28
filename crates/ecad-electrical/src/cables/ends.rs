//! Which end of a cable is which, worked out from where its cores land.
//!
//! # Semantics
//! - A cable has two ends, [`Side::From`] and [`Side::To`]. An end is the set of devices its cores land on at
//!   that end; a core is drawn either way round, so its wire's end A may be the cable's From or its To.
//! - An end at a network port is that port's device's, whatever its cores land on.
//! - The cable stores one fact: the device at its From end ([`ecad_model::Cable::from_end`], `cableedit {swap_ends}`
//!   writes it); with none, a device at the planned From location or function, else the device whose tag sorts first, is at From. Every other core is placed by what it lands on:
//!   a device sits at one end, so a core that lands on a device already placed puts its other end's device at the
//!   opposite end. A core that meets nothing placed lands where its location already is, else the device that sorts
//!   first goes to From. Nothing reads a wire's own A and B, so rewriting the wires keeps the ends.
//! - A device that lands cores at both ends is listed in [`Ends::both`]; the places of an end are read by
//!   [`Ends::places`], and an end that reaches more than one place is a Checks row.

use std::collections::{BTreeMap, BTreeSet};

use ecad_model::{CableId, DeviceId, Document, WireId};

use super::Side;
use super::slash::MAX_CABLE_MEMBERS;
use crate::locations::designations::Aspect;

/// A cable's two ends: which side each device its cores land on is at.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Ends {
    /// The side of each device a core lands on.
    pub side: BTreeMap<DeviceId, Side>,
    /// The cores whose wire runs From-last: its end B is the cable's From end.
    pub reversed: BTreeSet<WireId>,
    /// Devices that land cores at both ends.
    pub both: BTreeSet<DeviceId>,
}

impl Ends {
    /// The devices at `side`, in id order.
    pub fn devices(&self, side: Side) -> impl Iterator<Item = DeviceId> + '_ {
        self.side.iter().filter(move |(_, s)| **s == side).map(|(d, _)| *d)
    }

    /// The distinct locations of the devices at `side` (devices with none are left out), sorted.
    pub fn places(&self, doc: &Document, side: Side) -> BTreeSet<String> {
        self.devices(side).filter_map(|d| crate::locations::resolve(doc, d).value).collect()
    }
}

impl Side {
    /// 0 for From, 1 for To.
    pub(crate) fn slot(self) -> usize {
        match self {
            Side::From => 0,
            Side::To => 1,
        }
    }

    /// The other end.
    pub fn other(self) -> Side {
        match self {
            Side::From => Side::To,
            Side::To => Side::From,
        }
    }
}

/// Cable `k`'s ends as drawn (see the module).
pub fn ends(doc: &Document, k: CableId) -> Ends {
    let mut out = Ends::default();
    let Some(cab) = doc.cables().get(&k) else { return out };
    let dev = |t| doc.connection_points().get(&t).and_then(|x| x.device());
    let edges: Vec<(WireId, Option<DeviceId>, Option<DeviceId>)> = cab
        .cores
        .iter()
        .filter_map(|m| m.wire())
        .take(MAX_CABLE_MEMBERS)
        .filter_map(|w| {
            let [a, b] = doc.wires().get(&w)?.ends;
            Some((w, dev(a), dev(b)))
        })
        .collect();
    // A device's sort key: its tag, then its id, so nothing depends on the order the project was built in.
    let key = |d: DeviceId| (crate::devices::tags::tag_shown_of(doc, d).unwrap_or_default(), d);
    let all: BTreeSet<DeviceId> = edges.iter().flat_map(|(_, a, b)| a.iter().chain(b)).copied().collect();
    // The From end: the device the cable stores, else the one whose tag sorts first.
    // With none stored, a device at the planned From location or function, else the first by tag.
    let planned = |d: DeviceId| {
        let is = |aspect, have: Option<String>| {
            super::planned(doc, k, Side::From, aspect).is_some_and(|p| have.is_some_and(|h| h.eq_ignore_ascii_case(&p)))
        };
        is(Aspect::Location, crate::locations::resolve(doc, d).value) || is(Aspect::Function, crate::locations::resolve_function(doc, d).value)
    };
    let seed = cab
        .from_end
        .filter(|d| all.contains(d))
        .or_else(|| all.iter().copied().filter(|d| planned(*d)).min_by_key(|d| key(*d)))
        .or_else(|| all.iter().copied().min_by_key(|d| key(*d)));
    for (port, side) in [(&cab.ends.from.port, Side::From), (&cab.ends.to.port, Side::To)] {
        if let Some(p) = port.as_ref().filter(|p| doc.devices().contains_key(&p.device)) {
            out.side.insert(p.device, side);
        }
    }
    if let Some(d) = seed.filter(|_| out.side.is_empty()) {
        out.side.insert(d, Side::From);
    }
    let mut placed = vec![false; edges.len()];
    let mut location_side: BTreeMap<String, Option<Side>> = BTreeMap::new();
    loop {
        let mut moved = true;
        while moved {
            moved = false;
            for (i, (_, da, db)) in edges.iter().enumerate() {
                if placed[i] {
                    continue;
                }
                let sa = da.and_then(|d| out.side.get(&d).copied());
                let sb = db.and_then(|d| out.side.get(&d).copied());
                match (sa, sb) {
                    (Some(s), Some(t)) => {
                        if s == t {
                            out.both.extend(da.iter().chain(db.iter()).copied());
                        }
                    }
                    (Some(s), None) => {
                        if let Some(d) = db {
                            out.side.insert(*d, s.other());
                        }
                    }
                    (None, Some(t)) => {
                        if let Some(d) = da {
                            out.side.insert(*d, t.other());
                        }
                    }
                    (None, None) => continue,
                }
                placed[i] = true;
                moved = true;
            }
        }
        for (d, s) in &out.side {
            if let Some(l) = crate::locations::resolve(doc, *d).value {
                location_side.entry(l).and_modify(|x| *x = x.filter(|x| x == s)).or_insert(Some(*s));
            }
        }
        let Some(i) = placed.iter().position(|p| !p) else { break };
        let Some((_, da, db)) = edges.get(i) else { break };
        let by_place =
            |d: &Option<DeviceId>| d.and_then(|d| crate::locations::resolve(doc, d).value).and_then(|l| location_side.get(&l).copied().flatten());
        let (sa, sb) = match (by_place(da), by_place(db)) {
            (Some(s), _) => (s, s.other()),
            (None, Some(t)) => (t.other(), t),
            (None, None) => match (da, db) {
                (Some(x), Some(y)) if key(*y) < key(*x) => (Side::To, Side::From),
                _ => (Side::From, Side::To),
            },
        };
        if let Some(d) = da {
            out.side.entry(*d).or_insert(sa);
        }
        if let Some(d) = db {
            out.side.entry(*d).or_insert(sb);
        }
        placed[i] = true;
    }
    for (w, da, db) in &edges {
        let at = |d: &Option<DeviceId>| d.and_then(|d| out.side.get(&d).copied());
        let reversed = match (at(da), at(db)) {
            (Some(Side::To), _) | (_, Some(Side::From)) => true,
            (Some(Side::From), _) | (_, Some(Side::To)) => false,
            (None, None) => false,
        };
        if reversed {
            out.reversed.insert(*w);
        }
    }
    out
}
