//! `cloudchanges`: revision clouds round everything Compare says changed since a release.
//!
//! # Semantics
//! - The changes are [`ecad_electrical::releases::compare`]'s, from the revision given, else the newest issued, to the
//!   project as it stands; the outlines round them are [`ecad_electrical::releases::clouds::round_changes`]'.
//! - Every cloud is an ordinary one, as `revcloud` draws. All are one step: one undo takes them away. Run again, it adds
//!   clouds only for what has none of this revision's yet.
//! - Generated pages get none: nothing is drawn on them.

use std::collections::BTreeSet;

use ecad_canvas::geom::Vec2;
use ecad_canvas::{CommandSpec, Session};
use ecad_electrical::CmdError;
use ecad_electrical::commands::run::{Reply, Request};
use ecad_electrical::releases::{clouds, compare, revisions};
use ecad_electrical::styles::wire::WireDraws;
use ecad_electrical::wires::routes::LineWires;
use ecad_model::document::sheet::unit_scale;
use ecad_model::{Item, ItemId, ItemKind, Op};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::commands::input::{Command, Typed, typed};
use crate::commands::{in_any_page, plain_style};

/// The commands of this module with a typed input.
pub(crate) const TYPED: &[Typed] = &[Typed::of::<Cloudchanges>()];

/// The commands this module adds.
pub(crate) fn specs() -> Vec<CommandSpec> {
    vec![CommandSpec::new(Cloudchanges::ID, "Cloud what changed", typed::<Cloudchanges>)]
}

/// Draws revision clouds round everything that changed since a release, near changes in one cloud. They are ordinary clouds
/// afterwards, and one step to undo.
#[derive(Serialize, Deserialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
pub struct CloudchangesParams {
    /// The issued revision to compare from (default: the newest issued).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
}

/// What was drawn.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct CloudchangesReply {
    /// The revision compared from.
    pub from: String,
    /// How many clouds were drawn; none when everything that changed has one.
    pub clouds: usize,
    /// How many pages they are on.
    pub pages: usize,
}
impl Reply for CloudchangesReply {}

/// `cloudchanges`: clouds round what changed since a release.
pub enum Cloudchanges {}
impl Request for Cloudchanges {
    const ID: &'static str = "cloudchanges";
    type Params = CloudchangesParams;
    type Reply = CloudchangesReply;
}

fn plural(n: usize) -> &'static str {
    if n == 1 { "" } else { "s" }
}

impl Command for Cloudchanges {
    fn run(params: CloudchangesParams, s: &mut Session) -> Result<CloudchangesReply, CmdError> {
        in_any_page(s, |p, pg| {
            let newest = || revisions::issued(p.ledger.document()).first().map(|r| r.rev().to_string());
            let rev = params.from.or_else(newest).ok_or_else(|| CmdError::refused("No revision has been issued yet."))?;
            let from = super::compare::issued(p, &rev)?;
            let style = plain_style(p);
            let doc = p.ledger.document();
            let arc = clouds::SQUARE_MM * unit_scale(doc.settings().length_unit);
            let (lines, draws, none) = (LineWires::new(doc), WireDraws::new(doc), BTreeSet::new());
            let labels = |page| crate::wires::draw::labels_on_page_with(doc, &lines, page, &none, Default::default(), &draws);
            let mut round = clouds::round_changes(doc, &compare::rows(&from.doc, doc), labels);
            round.retain(|(page, _)| ecad_electrical::pages::generated::kind_of(doc, *page).is_none());
            let (mut ops, mut pages, mut drawn) = (Vec::new(), BTreeSet::new(), 0);
            for (page, corners) in round {
                let corners: Vec<Vec2> = corners.iter().map(|p| Vec2::new(p.x, p.y)).collect();
                let cloud = ecad_canvas::cmd::cloud_round(&corners, arc).and_then(|k| crate::convert::primitive_from(&k));
                let Some(cloud) = cloud else { continue };
                let id: ItemId = p.ids.fresh();
                ops.push(Op::AddItem { id, item: Item::new(page, style.clone(), ItemKind::Primitive(cloud)) });
                ops.extend(clouds::cloud_ops(doc, &mut p.ids, page, id));
                pages.insert(page);
                drawn += 1;
            }
            if !ops.is_empty() {
                p.apply_edit(pg, Cloudchanges::ID, "Cloud what changed", ops)?;
            }
            pg.echo(match drawn {
                0 => format!("Nothing changed since Rev {} is without a cloud.", from.rev),
                n => format!("Drew {n} revision cloud{} on {} page{}.", plural(n), pages.len(), plural(pages.len())),
            });
            Ok(CloudchangesReply { from: from.rev, clouds: drawn, pages: pages.len() })
        })
    }
}
