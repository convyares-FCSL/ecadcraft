//! The engine half of [`crate::references`]: picking a reference end through the canvas's fonts, and
//! the `cableslash` continue command run against a live [`crate::Project`].

use ecad_model::{CableId, PageId, Pt, RepresentationId};

use crate::styles::draw::LOOK;

/// The cable reference end at `p` on `page` within `radius`, measuring flags with the canvas's fonts
/// ([`ecad_electrical::references::cables::reference_at_measured`]).
pub fn reference_at(doc: &ecad_model::Document, page: PageId, p: Pt, radius: f64) -> Option<RepresentationId> {
    ecad_electrical::references::cables::reference_at_measured(doc, page, p, radius, &LOOK)
}

/// `cableslash` with an existing drawn cable's tag: a slash representation of `cable` on this page;
/// crossed lines in no cable become its new cores
/// ([`ecad_electrical::references::cables::plan_slash_continue`]). One transaction, `Cable slash`.
///
/// # Errors
/// A crossed line in another cable, more new lines than free cores; nothing is written then.
pub(crate) fn run_slash_continue(
    p: &mut crate::project::Project, pg: &mut crate::access::Pages<'_>, page: PageId, cable: CableId, from: Pt, to: Pt,
    found: &ecad_electrical::cables::slash::Crossings,
) -> Result<crate::cables::commands::CableslashReply, ecad_electrical::CmdError> {
    let doc = p.ledger.document();
    let crossed: Vec<ecad_model::CorePosition> = found.members.iter().map(|m| m.position).collect();
    let plan = ecad_electrical::references::cables::plan_slash_continue(doc, cable, &crossed)?;
    let mut ops = plan.ops;
    let (shows, plan) = (plan.shows, plan.crossed);
    let style = crate::commands::plain_style(p);
    let (item, rep, drawn) = ecad_electrical::cables::commands::draw::draw_slash(&mut p.ids, page, style, cable, from, to, shows);
    ops.extend(drawn);
    p.apply_edit(pg, "cableslash", "Cable slash", ops)?;
    Ok(crate::cables::commands::CableslashReply::Continued {
        cable,
        item,
        representation: rep,
        wires: plan.iter().filter_map(|w| w.position.wire()).collect(),
        cores: plan
            .iter()
            .map(|w| crate::cables::commands::CrossedCore { wire: w.position.wire(), route: w.position.route(), core: w.core.clone() })
            .collect(),
        ignored: found.ignored.iter().map(|(i, _)| *i).collect(),
        touched: found.touched.clone(),
    })
}
