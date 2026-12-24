//! The engine half of [`crate::references`]: picking a reference end through the canvas's fonts, and
//! the `cableslash` continue command run against a live [`crate::Project`].

use std::collections::BTreeMap;

use ecad_model::{CableId, ItemId, Op, PageId, Pt, Representation, RepresentationId, Subject};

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
    let (item, rep): (ItemId, RepresentationId) = (p.ids.fresh(), p.ids.fresh());
    let mut ops = plan.ops;
    let plan = plan.crossed;
    let style = crate::commands::plain_style(p);
    ops.push(Op::AddItem {
        id: item,
        item: ecad_model::Item { page, style, kind: ecad_model::ItemKind::Primitive(ecad_model::Primitive::Line { a: from, b: to }) },
    });
    ops.push(Op::LinkRepresentation {
        id: rep,
        rep: Representation {
            texts: Default::default(),
            description: None,
            subject: Subject::Cable(cable),
            page,
            form: ecad_model::Form::Drawn,
            role: ecad_model::Role::Slash,
            items: vec![item],
            connection_points: BTreeMap::new(),
        },
    });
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
