//! Which potential of the project each wire of a set takes.
//!
//! # Semantics
//! - A potential fits a wire by the kind stored with it: a phase, a neutral, an earth, a DC +, a DC 0 V or a DC −. Its name
//!   says nothing here.
//! - Where one fits it is taken, for the person to change; where several do, the person picks.
//! - The phases are in their stored order, so with no more phases than the set has lines each line takes its own, and once
//!   one line is picked the lines after it take the phases after it.

use std::collections::{BTreeMap, BTreeSet};

use ecad_model::{Document, PotentialId};

use super::{Conductor, Wires};

/// What a person chose for one wire.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Pick {
    /// It is given no potential: its own is that of what it meets.
    Without,
    /// One of the project's.
    Of(PotentialId),
    /// One to be added, by its name.
    New(String),
}

/// What was chosen for the wires; one not in it takes what fits.
pub type Picks = BTreeMap<Conductor, Pick>;

/// The potential one wire takes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Takes {
    /// One of the project's: picked, or the one that fits.
    Is(PotentialId),
    /// One to be added.
    New(String),
    /// None, as was chosen.
    Without,
    /// Several fit, and none is picked.
    Several,
    /// The project has none of its kind.
    Missing,
}

/// The project's potentials that fit `c`, in their stored order.
pub fn fits(doc: &Document, c: Conductor) -> Vec<PotentialId> {
    doc.settings().wiring.potentials.iter().filter(|p| p.kind == Some(c.kind())).map(|p| p.id).collect()
}

/// What `pick` is in the project: nothing for a potential that is gone, and the row itself once a new one is added.
pub fn picked(doc: &Document, pick: &Pick) -> Option<Takes> {
    let table = &doc.settings().wiring;
    match pick {
        Pick::Without => Some(Takes::Without),
        Pick::Of(id) => table.by_id(*id).map(|p| Takes::Is(p.id)),
        Pick::New(name) => Some(table.potential(name.trim()).map_or_else(|| Takes::New(name.trim().to_string()), |p| Takes::Is(p.id))),
    }
}

/// What each wire of `ticked` takes, in the order they are drawn.
pub fn takes(doc: &Document, wires: Wires, ticked: &BTreeSet<Conductor>, picks: &Picks) -> Vec<(Conductor, Takes)> {
    let own = |c: Conductor| picks.get(&c).and_then(|p| picked(doc, p));
    let phases = fits(doc, Conductor::L1);
    let is_line = |c: &Conductor| c.kind() == Conductor::L1.kind();
    let has = |c: &Conductor| ticked.contains(c);
    // The three lines of a three-phase set keep their places, also with one left out.
    let lines = wires.conductors().iter().filter(|c| is_line(c) && (wires == Wires::ThreePhase || has(c))).count();
    let mut out = Vec::new();
    let (mut line, mut last) = (0, None);
    for c in wires.conductors() {
        let of = if is_line(c) {
            if wires != Wires::ThreePhase && !has(c) {
                continue;
            }
            let all = phases.len() <= lines;
            let of = own(*c).unwrap_or_else(|| {
                let at = last.map(|n: usize| n + 1).or(all.then_some(line));
                match at.map(|n| phases.get(n)) {
                    Some(Some(p)) => Takes::Is(*p),
                    Some(None) if all => Takes::Missing,
                    _ => Takes::Several,
                }
            });
            line += 1;
            last = if let Takes::Is(id) = &of { phases.iter().position(|p| p == id).or(last) } else { last };
            of
        } else {
            own(*c).unwrap_or_else(|| match fits(doc, *c).as_slice() {
                [] => Takes::Missing,
                [one] => Takes::Is(*one),
                _ => Takes::Several,
            })
        };
        if has(c) {
            out.push((*c, of));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use Conductor::{L1, L2, L3, Minus, N, Pe, Plus, Zero};
    use ecad_model::Op;
    use ecad_model::connectivity::wiring::{PotentialDef, PotentialKind, default_potentials};

    /// What `read` sees of a project with potentials of these names and kinds, in this order.
    fn with<R>(rows: &[(&str, Option<PotentialKind>)], read: impl FnOnce(&Document, &[PotentialId]) -> R) -> R {
        let mut doc = Document::default();
        let before = doc.settings().clone();
        let mut after = before.clone();
        let like = default_potentials().remove(0);
        after.wiring.potentials.clear();
        for (name, kind) in rows {
            let id = after.wiring.new_potential_id(name);
            after.wiring.potentials.push(PotentialDef { id, name: name.parse().unwrap(), kind: *kind, prefix: None, ..like.clone() });
        }
        let ids: Vec<PotentialId> = after.wiring.potentials.iter().map(|p| p.id).collect();
        doc.with_applied(&[Op::SetProjectSettings { before, after }], |d| read(d, &ids)).unwrap()
    }

    const PHASE: Option<PotentialKind> = Some(PotentialKind::Phase);

    fn all(w: Wires) -> BTreeSet<Conductor> {
        w.conductors().iter().copied().collect()
    }

    /// The names mislead on purpose: only the stored kind and order count.
    #[test]
    fn the_kind_and_the_order_say_which_not_the_name() {
        let rows =
            [("Red", PHASE), ("L3", PHASE), ("L1", PHASE), ("PE", Some(PotentialKind::Neutral)), ("N", Some(PotentialKind::Earth)), ("L2", None)];
        with(&rows, |doc, ids| {
            let is = |n: usize| Takes::Is(ids[n]);
            let of = takes(doc, Wires::ThreePhase, &all(Wires::ThreePhase), &Picks::new());
            assert_eq!(of, [(L1, is(0)), (L2, is(1)), (L3, is(2)), (N, is(3)), (Pe, is(4))]);
            // A line left out keeps its phase to itself.
            let of = takes(doc, Wires::ThreePhase, &[L1, L3].into(), &Picks::new());
            assert_eq!(of, [(L1, is(0)), (L3, is(2))]);
        });
    }

    #[test]
    fn where_several_fit_the_person_picks_and_the_next_phases_follow() {
        let rows =
            [("L", PHASE), ("L1", PHASE), ("L2", PHASE), ("L3", PHASE), ("24V", Some(PotentialKind::DcPlus)), ("48V", Some(PotentialKind::DcPlus))];
        with(&rows, |doc, ids| {
            let is = |n: usize| Takes::Is(ids[n]);
            let three: BTreeSet<Conductor> = [L1, L2, L3].into();
            let of = |picks: Picks| takes(doc, Wires::ThreePhase, &three, &picks).into_iter().map(|t| t.1).collect::<Vec<_>>();
            assert_eq!(of(Picks::new()), [Takes::Several, Takes::Several, Takes::Several]);
            assert_eq!(of([(L1, Pick::Of(ids[1]))].into()), [is(1), is(2), is(3)]);
            assert_eq!(of([(L1, Pick::Of(ids[1])), (L3, Pick::Without)].into()), [is(1), is(2), Takes::Without]);
            // There is no phase after the last one: ECAD does not start again from the first.
            assert_eq!(of([(L1, Pick::Of(ids[3]))].into()), [is(3), Takes::Several, Takes::Several]);
            let dc = takes(doc, Wires::Dc, &all(Wires::Dc), &[(Plus, Pick::Of(ids[5]))].into());
            assert_eq!(dc, [(Plus, is(5)), (Zero, Takes::Missing), (Minus, Takes::Missing)]);
            assert_eq!(takes(doc, Wires::Dc, &[Plus].into(), &Picks::new()), [(Plus, Takes::Several)]);
        });
    }

    #[test]
    fn a_new_one_is_the_projects_once_it_is_there() {
        with(&[("N2", Some(PotentialKind::Neutral))], |doc, ids| {
            let gone = Pick::Of(PotentialId(7));
            let of = |c: Conductor, p: Pick| takes(doc, Wires::OnePhase, &[c].into(), &[(c, p)].into())[0].1.clone();
            assert_eq!(of(N, Pick::New(" n2 ".into())), Takes::Is(ids[0]));
            assert_eq!(of(Pe, Pick::New("PE".into())), Takes::New("PE".into()));
            assert_eq!(of(N, gone), Takes::Is(ids[0]), "a potential taken out of the project was never picked");
        });
    }
}
