//! The page type and folder commands: `folderprops`, `renumberpages` and
//! `deletepage`. The rules (folder starts, renumbering, check rows) are [`ecad_electrical::pages::page_types`].
//!
//! `deletepage` is a shim: its params read the JSON, the rules in [`ecad_electrical::pages::commands::page_types`] decide,
//! [`ecad_electrical::pages::erase::erase_pages`] gives what erasing everything drawn on the pages records, and the shim opens the page shown, commits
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
            let plan = rules::plan_deletepage(p.ledger.document(), &ids, active, &ecad_electrical::pages::erase::erase_pages)?;
            if let Some(to) = plan.show {
                p.open_page(pg, to).map_err(CmdError::from)?;
            }
            p.apply_edit(pg, Deletepage::ID, "Delete page", plan.ops)?;
            pg.echo(plan.message.clone());
            Ok(DeletepageReply { deleted: ids.clone(), message: plan.message })
        })
    }
}
