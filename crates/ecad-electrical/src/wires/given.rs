//! What each wire takes its type, colour, size and look from when it has none of its own ([`WireFrom`]), kept so that an edit
//! redraws and works out again only the wires that take them from another potential than before, or from one that changed.
//!
//! # Update map
//! - A net an edit touches ([`Touch::nets`]) is read again: its own potential, or the one that feeds it; of a return joined to earth,
//!   which of the two each wire is of.
//! - A net that is fed through a touched one is read again too, unless the touched net has the potentials of its own it had: a
//!   wire more on 24V changes nothing past 24V's contacts, and one that joins 24V to L1 does. A wire deleted may leave a part
//!   of the net without it: the nets
//!   across the devices of that part are read again ([`Given::past`]).
//! - The wire of a potential changed ([`Touch::potentials`]): the wires that take it, which are kept by potential.
//! - Any other change of the potentials table, and the standard ([`Touch::all_traces`]), is read by every net: all are read
//!   again, and compared.
//!
//! A wire's own size, colour, type or route reaches its pages by itself ([`crate::pages::view`]).

use std::collections::{BTreeMap, BTreeSet};

use ecad_model::connectivity::earthing::Sides;
use ecad_model::{Document, NetKey, Node, PageId, PotentialId, WireId};

use crate::circuits::RatedSubject;
use crate::circuits::incoming::crossed_from;
use crate::circuits::kept::Touch;
use crate::circuits::paths::Paths;
use crate::circuits::supply::{is_named, potentials_on};
use crate::styles::wire::{WireDraws, WireFrom, taken_from};

/// See the module's page.
#[derive(Debug, Default)]
pub(crate) struct Given {
    /// What every wire takes from, of those that take from a potential.
    wires: BTreeMap<WireId, WireFrom>,
    /// The wires that take from each potential: `wires` the other way round.
    takers: BTreeMap<PotentialId, BTreeSet<WireId>>,
    /// The potentials on every net with a wire and a potential of its own: what is past it reads them all.
    named: BTreeMap<NetKey, BTreeSet<PotentialId>>,
    /// The nets passed to tell what feeds each other net with a wire.
    fed: BTreeMap<NetKey, BTreeSet<NetKey>>,
    /// The nets each net feeds: `fed` the other way round.
    feeds: BTreeMap<NetKey, BTreeSet<NetKey>>,
    /// How many nets were read since this was made.
    read: u64,
}

/// The wires that take their type, colour, size or look from something else than before.
#[derive(Debug, Default)]
pub(crate) struct Rewired {
    pub(crate) wires: BTreeSet<WireId>,
    /// The pages they are drawn on.
    pub(crate) pages: BTreeSet<PageId>,
}

impl Given {
    pub(crate) fn build(doc: &Document) -> Given {
        let mut out = Given::default();
        for (n, _) in doc.connectivity().nets() {
            out.read_net(doc, n);
        }
        out
    }

    /// How many nets were read so far.
    pub(crate) fn read(&self) -> u64 {
        self.read
    }

    /// What wire `w` takes from.
    pub(super) fn from(&self, w: WireId) -> Option<WireFrom> {
        self.wires.get(&w).copied()
    }

    /// What the wires of `doc`, the document this follows, take from their potentials: no net is traced again for it.
    pub(crate) fn draws(&self, doc: &Document) -> WireDraws {
        let conn = doc.connectivity();
        let of_net = |n: NetKey| conn.net(n).and_then(|net| net.wires.iter().find_map(|w| self.from(*w)));
        WireDraws::of(doc, self.named.keys().chain(self.fed.keys()).map(|n| (*n, of_net(*n))).collect())
    }

    /// The wires that take from potential `p`, if any does.
    pub(super) fn takers(&self, p: PotentialId) -> Option<&BTreeSet<WireId>> {
        self.takers.get(&p)
    }

    /// Whether it holds what a new one of `doc` would.
    pub(crate) fn as_built(&self, doc: &Document) -> bool {
        let new = Given::build(doc);
        (&self.wires, &self.takers, &self.named, &self.fed) == (&new.wires, &new.takers, &new.named, &new.fed)
    }

    /// Follow a commit that made `doc` and reached `touch`; the wires that take from another potential, or from one whose
    /// wire changed.
    pub(crate) fn update(&mut self, doc: &Document, touch: &Touch) -> Rewired {
        let mut wires = if touch.all_traces {
            let was = std::mem::take(self);
            self.read = was.read;
            for (n, _) in doc.connectivity().nets() {
                self.read_net(doc, n);
            }
            let both: BTreeSet<WireId> = was.wires.keys().chain(self.wires.keys()).copied().collect();
            both.into_iter().filter(|w| was.wires.get(w) != self.wires.get(w)).collect()
        } else {
            self.follow(doc, touch)
        };
        wires.extend(touch.potentials.iter().filter_map(|p| self.takers.get(p)).flatten());
        wires.retain(|w| doc.wires().contains_key(w));
        let pages = wires.iter().flat_map(|w| crate::wires::routes::wire_pages(doc, *w)).collect();
        Rewired { wires, pages }
    }

    /// Read again what `touch` reaches; the wires that take from something else.
    fn follow(&mut self, doc: &Document, touch: &Touch) -> BTreeSet<WireId> {
        let mut again: BTreeSet<NetKey> = touch.nets.clone();
        for n in &touch.nets {
            let now = potentials_on(doc, *n);
            if now.is_empty() || self.named.get(n) != Some(&now) {
                again.extend(self.feeds.get(n).into_iter().flatten());
            }
        }
        let gone: Vec<WireId> = touch
            .retrace
            .iter()
            .filter_map(|s| if let RatedSubject::Wire(w) = s { Some(*w) } else { None })
            .filter(|w| !doc.wires().contains_key(w))
            .collect();
        if !gone.is_empty() {
            // The part a deleted wire leaves is another net, with a key that was not read before.
            let paths = Paths::new(doc);
            again.extend(touch.nets.iter().filter(|n| !self.named.contains_key(n)).flat_map(|n| self.past(&paths, *n)));
        }
        for w in gone {
            self.take(w, None);
        }
        again.into_iter().flat_map(|n| self.read_net(doc, n)).collect()
    }

    /// The nets that may have been fed through what is now net `n`: those across the devices it ends at, and what they feed. A
    /// net with a potential is fed through none.
    fn past(&self, doc: &Paths<'_>, n: NetKey) -> BTreeSet<NetKey> {
        let conn = doc.connectivity();
        let mut out = BTreeSet::new();
        for t in conn.net(n).into_iter().flat_map(|net| net.connection_points.iter().copied()) {
            let mut across = crossed_from(doc, t);
            let owner = doc.connection_points().get(&t).and_then(|p| p.device());
            // Only a terminal's own points are joined to it, not those of the whole strip.
            if let Some(c) = owner.filter(|c| doc.strip(*c).is_none()) {
                across.extend(doc.connection_points_of(c).map(|(t, _)| t));
            }
            for y in across.into_iter().filter_map(|t| conn.net_of(&Node::ConnectionPoint(t))).filter(|y| !is_named(doc, *y)) {
                out.insert(y);
                out.extend(self.feeds.get(&y).into_iter().flatten());
            }
        }
        out
    }

    /// Wire `w` takes from `from` now; whether that is something else than before.
    fn take(&mut self, w: WireId, from: Option<WireFrom>) -> bool {
        let was = match from {
            Some(from) => self.wires.insert(w, from),
            None => self.wires.remove(&w),
        };
        if was == from {
            return false;
        }
        if let Some(p) = was.and_then(WireFrom::potential)
            && let Some(takers) = self.takers.get_mut(&p)
        {
            takers.remove(&w);
            if takers.is_empty() {
                self.takers.remove(&p);
            }
        }
        if let Some(p) = from.and_then(WireFrom::potential) {
            self.takers.entry(p).or_default().insert(w);
        }
        true
    }

    /// Read net `n` again, which may be gone; its wires that take from something else than before.
    fn read_net(&mut self, doc: &Document, n: NetKey) -> Vec<WireId> {
        self.read += 1;
        self.named.remove(&n);
        for by in self.fed.remove(&n).into_iter().flatten() {
            if let Some(feeds) = self.feeds.get_mut(&by) {
                feeds.remove(&n);
                if feeds.is_empty() {
                    self.feeds.remove(&by);
                }
            }
        }
        // A net with no wire takes nothing.
        let Some(net) = doc.connectivity().net(n).filter(|net| !net.wires.is_empty()) else { return Vec::new() };
        let (from, by) = taken_from(doc, n);
        match from {
            Some(WireFrom::Potential(_)) => {
                self.named.insert(n, potentials_on(doc, n));
            }
            _ => {
                for x in &by {
                    self.feeds.entry(*x).or_default().insert(n);
                }
                self.fed.insert(n, by);
            }
        }
        let sides = Sides::on(doc, n);
        let of_side = |w: WireId| sides.as_ref().and_then(|sides| sides.of_wire(w)).map(WireFrom::Potential);
        net.wires.iter().copied().filter(|w| self.take(*w, of_side(*w).or(from))).collect()
    }
}
