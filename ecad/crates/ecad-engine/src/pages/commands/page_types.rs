//! The page type and folder commands: `folderprops`, `renumberpages` and
//! `deletepage`. The rules (folder starts, renumbering, check rows) are [`ecad_electrical::pages::page_types`].
//!
//! `deletepage` is a shim: its params read the JSON, the rules in [`ecad_electrical::pages::commands::page_types`] decide,
//! [`erase_pages`] gives what erasing everything drawn on the pages records, and the shim opens the page shown, commits
//! the ops, echoes and answers with its typed reply. `folderprops` and `renumberpages` are generic.

use cadcraft_engine::{CommandSpec, Session};
use ecad_electrical::CmdError;
use ecad_electrical::commands::run::{Reply, Request};
use ecad_electrical::pages::commands::page_types::{self as rules, MAX_PAGES};
use ecad_model::PageId;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::commands::in_project;
use crate::commands::input::{Command, Typed};
use ecad_electrical::commands::input::Bounded;

/// The commands of this module with a typed input.
pub(crate) const TYPED: &[Typed] = &[Typed::of::<Deletepage>()];

/// The commands this module adds (registered in [`crate::commands::specs`]).
pub(crate) fn specs() -> Vec<CommandSpec> {
    vec![CommandSpec::new(Deletepage::ID, "Delete Page", crate::commands::input::typed::<Deletepage>).noundo()]
}

/// Deletes pages with what is drawn on them (as erasing all of it would): `page`, or several `pages`. A panel layout page
/// goes with its enclosure instead (`deleteenclosure`). One transaction; undo brings everything back.
#[derive(Serialize, Deserialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
pub struct DeletepageParams {
    /// The page.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page: Option<PageId>,
    /// Several pages (at most 1000).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pages: Option<Bounded<PageId, 0, MAX_PAGES>>,
}

/// What `deletepage` did.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct DeletepageReply {
    /// The pages deleted.
    pub deleted: Vec<PageId>,
    /// What was done, in words.
    pub message: String,
}
impl Reply for DeletepageReply {}

/// `deletepage`: delete generated pages.
pub enum Deletepage {}
impl Request for Deletepage {
    const ID: &'static str = "deletepage";
    type Params = DeletepageParams;
    type Reply = DeletepageReply;
}

impl Command for Deletepage {
    fn run(params: DeletepageParams, s: &mut Session) -> Result<DeletepageReply, CmdError> {
        let ids: Vec<PageId> = match (params.pages, params.page) {
            (Some(pages), _) => pages.0,
            (None, Some(page)) => vec![page],
            (None, None) => return Err(CmdError::input("`page` (hex id) is required")),
        };
        in_project(s, |p, pg, active| {
            let plan = rules::plan_deletepage(p.ledger.document(), &ids, active, &erase_pages)?;
            if let Some(to) = plan.show {
                p.open_page(pg, to).map_err(CmdError::from)?;
            }
            p.apply_edit(pg, Deletepage::ID, "Delete page", plan.ops)?;
            pg.echo(plan.message.clone());
            Ok(DeletepageReply { deleted: ids.clone(), message: plan.message })
        })
    }
}

/// Everything drawn on `pages` erased, as erasing all of it on the page would: each representation with its items,
/// the loose items, and what the erase takes along (a device whose last symbol was there, the connection points only
/// those symbols showed, a cable slash's members, the routes drawn there; routes landing on them end free). The
/// notes say what went besides the pages.
fn erase_pages(doc: &ecad_model::Document, pages: &std::collections::BTreeSet<PageId>) -> (Vec<ecad_model::Op>, Vec<String>) {
    use ecad_model::Op;
    let mut ops = Vec::new();
    let mut unlinked = Vec::new();
    let mut in_reps = std::collections::BTreeSet::new();
    for page in pages {
        for (id, r) in doc.representations_on(*page) {
            ops.push(Op::UnlinkRepresentation { id, rep: r.clone() });
            for i in &r.items {
                in_reps.insert(*i);
                if let Some(item) = doc.items().get(i) {
                    ops.push(Op::RemoveItem { id: *i, item: item.clone() });
                }
            }
            unlinked.push((id, r.clone()));
        }
        for (i, item) in doc.items_on(*page) {
            if !in_reps.contains(&i) {
                ops.push(Op::RemoveItem { id: i, item: item.clone() });
            }
        }
    }
    let (more, notes) = ecad_electrical::devices::merge::erase_followups(doc, &unlinked);
    ops.extend(more);
    ops.extend(ecad_electrical::references::cables::slash_erase_followups(doc, &unlinked));
    crate::translate::erase_routes(doc, &unlinked, &mut ops);
    crate::translate::merge_route_edits(&mut ops);
    (ops, notes)
}
