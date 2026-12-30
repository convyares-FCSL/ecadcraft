//! The supplies that come in, each with its lines and its ways back.
//!
//! # Semantics
//! - What they are is in [`potentials`](super): which lines come in, and which way back belongs to which.
//! - What nothing says of the ways back is the same for every line with one supply typed, so it is worked out once for each such supply.

use super::super::steps::{Step, count};
use super::*;

/// How the ways back of a supply were found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Ties {
    /// The drawing or the table says it.
    Known,
    /// Nothing says whose they are.
    Free,
    /// They belong to another supply.
    Anothers,
}

/// A supply that comes in.
struct Incoming<'p> {
    supply: Supply,
    returns: Vec<PotentialId>,
    ties: Ties,
    lines: Vec<&'p PotentialDef>,
}

/// Whether way back `p` is one for DC where `s` is DC, or for AC where it is AC: by the supply typed for it, else by its kind.
fn is_alike(p: &PotentialDef, s: Supply) -> bool {
    p.supply.map_or(p.kind == Some(PotentialKind::Dc0V), is_dc) == is_dc(s)
}

/// Those of the ways back `all` that suit the supply `s` best: with the same typed, else with none, else with another.
fn first_of(s: Supply, all: &[&PotentialDef]) -> Vec<PotentialId> {
    count(Step::Table, all.len());
    let those = |is: &dyn Fn(&PotentialDef) -> bool| all.iter().filter(|p| is(p)).map(|p| p.id).collect::<Vec<_>>();
    let tiers = [
        those(&|p| p.supply == Some(s)),
        those(&|p| p.supply.is_none() && is_alike(p, s)),
        those(&|p| p.supply.is_some() && is_alike(p, s)),
        those(&|p| p.supply.is_none()),
    ];
    tiers.into_iter().find(|t| !t.is_empty()).unwrap_or_default()
}

/// What the ways back are for a supply that none of them is said to belong to.
struct Unsaid {
    supply: Supply,
    returns: (Vec<PotentialId>, Ties),
    /// All that could be its own.
    could: Vec<PotentialId>,
}

/// The ways back that are drawn.
pub(super) struct Returns<'p> {
    all: Vec<&'p PotentialDef>,
    free: Vec<&'p PotentialDef>,
    owned: BTreeMap<Owner, Vec<&'p PotentialDef>>,
    unsaid: Vec<Unsaid>,
}

impl<'p> Returns<'p> {
    fn unsaid(&mut self, s: Supply) -> Option<&Unsaid> {
        let known = self.unsaid.iter().position(|x| x.supply == s);
        let at = known.unwrap_or_else(|| {
            let alike = |of: &[&'p PotentialDef]| of.iter().copied().filter(|p| is_alike(p, s)).collect::<Vec<_>>();
            let free = alike(&self.free);
            let none: Vec<_> = self.all.iter().copied().filter(|p| p.supply.is_none()).collect();
            let found =
                [(first_of(s, &free), Ties::Free), (first_of(s, &alike(&self.all)), Ties::Anothers)].into_iter().find(|(of, _)| !of.is_empty());
            self.unsaid.push(Unsaid {
                supply: s,
                returns: found.unwrap_or_else(|| (first_of(s, &none), Ties::Free)),
                could: free.iter().filter(|p| p.supply.is_none_or(|own| own == s)).map(|p| p.id).collect(),
            });
            self.unsaid.len() - 1
        });
        self.unsaid.get(at)
    }

    /// The ways back of a line with the supply `s` of its own that belongs to `owner`.
    fn of(&mut self, s: Supply, owner: Option<Owner>) -> (Vec<PotentialId>, Ties) {
        let own = owner.and_then(|owner| self.owned.get(&owner)).into_iter().flatten().copied().filter(|p| is_alike(p, s)).collect::<Vec<_>>();
        if !own.is_empty() {
            return (first_of(s, &own), Ties::Known);
        }
        self.unsaid(s).map_or((Vec::new(), Ties::Free), |x| x.returns.clone())
    }
}

impl Potentials<'_, '_> {
    /// The conductors of each mains, and what is not known of their ways back.
    pub(super) fn mains(&self) -> (Vec<Vec<(PotentialId, Volts)>>, Vec<Doubt>) {
        let drawn = |p: &&PotentialDef| !self.nets_of(p).is_empty();
        let mut out: Vec<Incoming<'_>> = Vec::new();
        let mut ways_back = self.returns();
        let lines: Vec<&PotentialDef> = self.table().iter().filter(|p| self.comes_in(p)).collect();
        if let Some(supply) = lines.iter().find(|p| self.follows(p)).and_then(|p| self.supply_of(p)) {
            let mut returns: Vec<PotentialId> = ways_back.all.iter().filter(|p| p.follows_incoming).map(|p| p.id).collect();
            if returns.is_empty() && !self.assumed_for.is_empty() {
                let is_free = |p: &&PotentialDef| !self.nets_of(p).iter().any(|n| self.made.contains(n));
                returns = first_of(supply, &ways_back.all.iter().copied().filter(is_free).collect::<Vec<_>>());
            }
            let lines = lines.iter().copied().filter(|p| self.follows(p)).collect();
            out.push(Incoming { supply, returns, ties: Ties::Known, lines });
        }
        // Those with a supply of their own, by whose they are and what they go back by.
        let mut alike: BTreeMap<(Option<Owner>, Vec<PotentialId>), Vec<usize>> = BTreeMap::new();
        for p in lines.into_iter().filter(|p| !self.follows(p)) {
            // A phase that is not drawn still has its place beside the others.
            let Some(supply) = p.supply.filter(|s| drawn(&p) || !is_dc(*s)) else { continue };
            let owner = self.owner(p);
            let (returns, ties) = ways_back.of(supply, owner);
            let is_same = |x: &Incoming<'_>| match (x.supply, supply) {
                // Plus and minus with no 0 V drawn between them are the two sides of one.
                (Supply::Dc { nominal: a }, Supply::Dc { nominal: b }) => {
                    a.0.abs() == b.0.abs() && is_plus(p).is_some_and(|own| x.lines.iter().all(|l| is_plus(l) == Some(!own)))
                }
                (own, other) => own == other,
            };
            let others = alike.entry((owner, returns.clone())).or_default();
            // Two DC lines with a 0 V are never one.
            let can_be = if is_dc(supply) && !returns.is_empty() { &[] } else { others.as_slice() };
            count(Step::Table, 1 + can_be.len());
            match can_be.iter().copied().find(|i| out.get(*i).is_some_and(is_same)) {
                Some(i) => out.get_mut(i).into_iter().for_each(|x| x.lines.push(p)),
                None => {
                    others.push(out.len());
                    out.push(Incoming { supply, returns, ties, lines: vec![p] });
                }
            }
        }
        let doubts = self.doubt_returns(&mut out, &mut ways_back);
        let conductors = |Incoming { supply, returns, mut lines, .. }: Incoming<'_>| {
            // A table with more lines than the supply has phases (`L` beside `L1` to `L3`): those that are drawn count.
            if lines.len() > 3 {
                lines.retain(drawn);
            }
            let lines = lines.into_iter().enumerate().filter(|(_, p)| drawn(p)).map(|(n, p)| (p.id, volts(p, supply, n)));
            let lines: Vec<_> = lines.collect();
            (!lines.is_empty()).then(|| lines.into_iter().chain(returns.into_iter().map(|r| (r, Volts::default()))).collect())
        };
        (out.into_iter().filter_map(conductors).collect(), doubts)
    }

    /// The ways back that are drawn.
    pub(super) fn ways_back(&self) -> impl Iterator<Item = &PotentialDef> {
        self.table().iter().filter(|p| p.goes_back() && !self.nets_of(p).is_empty())
    }

    fn returns(&self) -> Returns<'_> {
        let mut out = Returns { all: self.ways_back().collect(), free: Vec::new(), owned: BTreeMap::new(), unsaid: Vec::new() };
        for p in out.all.iter().copied() {
            match self.owner(p) {
                Some(owner) => out.owned.entry(owner).or_default().push(p),
                None => out.free.push(p),
            }
        }
        out
    }

    /// What is not known of the ways back of `all`. Several supplies that could each have any of some ways back get all of these.
    fn doubt_returns(&self, all: &mut [Incoming<'_>], ways_back: &mut Returns<'_>) -> Vec<Doubt> {
        let drawn = |x: &Incoming<'_>| x.lines.iter().find(|p| !self.nets_of(p).is_empty()).map(|p| p.id);
        // The first two supplies with each way back that nothing says the supply of.
        let mut with: BTreeMap<PotentialId, Vec<usize>> = BTreeMap::new();
        for (i, x) in all.iter().enumerate().filter(|(_, x)| x.ties == Ties::Free && drawn(x).is_some()) {
            for r in &x.returns {
                let of = with.entry(*r).or_default();
                if of.len() < 2 {
                    of.push(i);
                }
            }
        }
        let mut out = Vec::new();
        for (i, x) in all.iter_mut().enumerate() {
            let Some(line) = drawn(x) else { continue };
            let is_shared = x.ties == Ties::Free && x.returns.iter().filter_map(|r| with.get(r)).flatten().any(|other| *other != i);
            let could = if is_shared { ways_back.unsaid(x.supply).map(|own| own.could.clone()).unwrap_or_default() } else { Vec::new() };
            if could.len() > 1 {
                x.returns.clone_from(&could);
                out.push(Doubt::SeveralReturns { line, returns: could });
            } else if x.ties == Ties::Anothers {
                out.push(Doubt::AnothersReturn { line, returns: x.returns.clone() });
            }
        }
        out
    }
}
