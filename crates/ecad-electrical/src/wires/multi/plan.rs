//! What drawing a set records: its wires, planned as they would be one by one, in one edit.

use std::collections::BTreeSet;

use ecad_model::{Document, IdAllocator, Op, PageId, Pt, RouteId, Style};

use super::hold::Hold;
use crate::CmdError;
use crate::wires::joining::{WireInput, WirePlan, plan_wire};

/// What the wires of a set have in common.
#[derive(Debug, Clone)]
pub struct Common<'a> {
    pub page: PageId,
    pub style: Style,
    pub tolerance: f64,
    pub quiet: &'a [Pt],
    pub max_points: usize,
}

/// The potential each wire is given: the one the set names for it, unless what it is on at either end has one already.
pub fn given(doc: &Document, potentials: &[Option<String>], ends: [&Hold; 2]) -> Vec<Option<String>> {
    let has = |i: usize| ends.iter().any(|h| h.potential(doc, i).is_some());
    potentials.iter().enumerate().map(|(i, p)| p.clone().filter(|_| !has(i))).collect()
}

/// Plans the `wires` of a set, each with its potential.
///
/// # Errors
/// What refuses a wire ([`plan_wire`]); a potential the project does not have; two wires that would make one line with a
/// third.
pub fn plan(
    doc: &Document, ids: &mut IdAllocator, common: &Common<'_>, wires: &[Vec<Pt>], potentials: &[Option<String>],
) -> Result<(Vec<Op>, Vec<WirePlan>), CmdError> {
    let (mut ops, mut plans) = (Vec::new(), Vec::with_capacity(wires.len()));
    let mut changed: BTreeSet<RouteId> = BTreeSet::new();
    for (i, points) in wires.iter().enumerate() {
        let potential = potentials.get(i).and_then(Option::as_deref);
        if let Some(p) = potential.filter(|p| doc.settings().wiring.potential(p).is_none()) {
            return Err(CmdError::refused(format!("The project has no potential {p}. Add it to the Potentials table first. Nothing was drawn.")));
        }
        let input = WireInput {
            page: common.page,
            style: common.style.clone(),
            points: points.clone(),
            potential,
            join: true,
            tol: common.tolerance,
            quiet: common.quiet,
            max_points: common.max_points,
        };
        let mut plan = plan_wire(doc, ids, input)?;
        for op in &plan.ops {
            if let Op::ModifyRoute { id, .. } | Op::RemoveRoute { id, .. } = op
                && !changed.insert(*id)
            {
                return Err(CmdError::refused("Two of the wires would join the same line. Draw them in two goes. Nothing was drawn."));
            }
        }
        ops.append(&mut plan.ops);
        plans.push(plan);
    }
    Ok((ops, plans))
}
