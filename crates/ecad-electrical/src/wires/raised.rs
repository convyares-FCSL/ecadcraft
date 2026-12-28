//! The minimum size each wire was last read with, kept so that an edit redraws only the pages where a size really changed.
//!
//! # Update map
//! Nothing is kept while no potential has a minimum size, and an edit then costs nothing here. With one:
//! - A net an edit touches ([`Touch::nets`]) is read again: what feeds it, and the minimum of its wires.
//! - A net that is fed through a touched one is read again too, unless the touched net has a potential of its own and gives
//!   the same minimum as before: a wire more on 24V changes nothing past 24V's contacts.
//! - The potentials table, the default `wiring.minimum_sizes` and the standard ([`Touch::all_traces`]) are read by every net:
//!   all are read again, and compared.
//!
//! A page is redrawn when a wire on it is shown with another size than it was. A wire's own size, type or route reaches its
//! pages by itself ([`crate::pages::view`]).

use crate::circuits::paths::Paths;
use std::collections::{BTreeMap, BTreeSet};

use ecad_model::objects::wire::WireSize;
use ecad_model::{Document, NetKey, PageId, WireId};

use super::minimum::{Minimums, applies, typed};
use crate::circuits::RatedSubject;
use crate::circuits::kept::Touch;
use crate::circuits::supply::{feeding, is_named};
use crate::styles::wire::WireDraws;

#[derive(Debug, Default)]
pub(crate) struct Raised {
    /// Whether any potential has a minimum size.
    on: bool,
    /// The minimum of every wire that has one, in mm².
    wires: BTreeMap<WireId, f64>,
    /// The minimum of every net with a potential of its own.
    named: BTreeMap<NetKey, Option<f64>>,
    /// The nets that feed each other net, as they were read.
    fed: BTreeMap<NetKey, BTreeSet<NetKey>>,
    /// The nets each net feeds: `fed` the other way round.
    feeds: BTreeMap<NetKey, BTreeSet<NetKey>>,
    /// How many nets were read since this was made.
    read: u64,
}

impl Raised {
    pub(crate) fn build(doc: &Document) -> Raised {
        let minimums = Minimums::new(doc);
        let mut out = Raised { on: minimums.any(), ..Raised::default() };
        if out.on {
            for (n, _) in doc.connectivity().nets() {
                out.read_net(doc, &minimums, n);
            }
        }
        out
    }

    /// Whether an edit's reach is to be noted for [`Raised::update`].
    pub(crate) fn on(&self) -> bool {
        self.on
    }

    /// How many nets were read so far.
    pub(crate) fn read(&self) -> u64 {
        self.read
    }

    /// Whether it holds what a new one of `doc` would.
    pub(crate) fn as_built(&self, doc: &Document) -> bool {
        let new = Raised::build(doc);
        (self.on, &self.wires, &self.named, &self.fed) == (new.on, &new.wires, &new.named, &new.fed)
    }

    /// Follow a commit that made `doc` and reached `touch` (`None`: nothing was kept before it); the pages where a wire
    /// is shown with another size.
    pub(crate) fn update(&mut self, doc: &Document, touch: Option<&Touch>) -> BTreeSet<PageId> {
        let minimums = Minimums::new(doc);
        if !minimums.any() && !self.on {
            return BTreeSet::new();
        }
        let changed = match touch {
            Some(touch) if minimums.any() && !touch.all_traces => self.follow(doc, &minimums, touch),
            _ => {
                let new = Raised { read: self.read, ..Raised::default() };
                let was = std::mem::replace(self, new);
                self.on = minimums.any();
                if self.on {
                    for (n, _) in doc.connectivity().nets() {
                        self.read_net(doc, &minimums, n);
                    }
                }
                let both: BTreeSet<WireId> = was.wires.keys().chain(self.wires.keys()).copied().collect();
                both.into_iter().filter(|w| was.wires.get(w) != self.wires.get(w)).map(|w| (w, was.wires.get(&w).copied())).collect()
            }
        };
        self.pages(doc, changed)
    }

    /// Read again what `touch` reaches; the wires whose minimum changed, each with the one it had.
    fn follow(&mut self, doc: &Document, minimums: &Minimums, touch: &Touch) -> Vec<(WireId, Option<f64>)> {
        let mut again: BTreeSet<NetKey> = touch.nets.clone();
        for n in &touch.nets {
            let now = is_named(doc, *n).then(|| of_net(doc, minimums, *n));
            if now.is_none() || self.named.get(n).copied() != now {
                again.extend(self.feeds.get(n).into_iter().flatten());
            }
        }
        for s in &touch.retrace {
            if let RatedSubject::Wire(w) = s
                && !doc.wires().contains_key(w)
            {
                self.wires.remove(w);
            }
        }
        again.into_iter().flat_map(|n| self.read_net(doc, minimums, n)).collect()
    }

    /// Read net `n` again, which may be gone; its wires whose minimum changed, each with the one it had.
    fn read_net(&mut self, doc: &Document, minimums: &Minimums, n: NetKey) -> Vec<(WireId, Option<f64>)> {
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
        let Some(net) = doc.connectivity().net(n) else { return Vec::new() };
        let least = if is_named(doc, n) {
            let least = of_net(doc, minimums, n);
            self.named.insert(n, least);
            least
        } else {
            let (potentials, mut by) = feeding(&Paths::new(doc), n);
            by.remove(&n);
            for x in &by {
                self.feeds.entry(*x).or_default().insert(n);
            }
            self.fed.insert(n, by);
            minimums.largest(potentials).map(|m| m.size.0)
        };
        let mut changed = Vec::new();
        for w in &net.wires {
            let was = match least {
                Some(size) => self.wires.insert(*w, size),
                None => self.wires.remove(w),
            };
            if was != least {
                changed.push((*w, was));
            }
        }
        changed
    }

    /// The pages of those of `changed` that are shown with another size than the minimum they had gave them.
    fn pages(&self, doc: &Document, changed: Vec<(WireId, Option<f64>)>) -> BTreeSet<PageId> {
        let mut out = BTreeSet::new();
        if changed.is_empty() {
            return out;
        }
        let draws = WireDraws::new(doc);
        for (w, was) in changed.into_iter().filter(|(w, _)| applies(doc, *w) && typed(doc, *w).is_none()) {
            let size = draws.type_size(doc, w).and_then(|t| WireSize::parse(&t)).and_then(WireSize::mm2);
            let shown = |least: Option<f64>| size.map(|s| s.max(least.unwrap_or(s)));
            if shown(was) != shown(self.wires.get(&w).copied()) {
                out.extend(crate::wires::routes::wire_pages(doc, w));
            }
        }
        out
    }
}

/// The minimum of net `n`, in mm².
fn of_net(doc: &Document, minimums: &Minimums, n: NetKey) -> Option<f64> {
    minimums.of_net(doc, n).map(|m| m.size.0)
}
