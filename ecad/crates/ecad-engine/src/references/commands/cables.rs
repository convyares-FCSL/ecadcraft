//! `cablegoto`: opens the other end's page and moves the view
//! there, so it is the engine's; its interactive form is in [`crate::references::interact::cables`]. The other cable
//! reference commands are generic ([`ecad_electrical::references::commands::cables`]).

use cadcraft_engine::Session;
use ecad_electrical::CmdError;
use ecad_electrical::commands::run::{Reply, Request};
use ecad_electrical::references::commands::cables as rules;
use ecad_model::{ItemId, PageId, RepresentationId};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::commands::in_any_page;
use crate::commands::input::{Command, Typed};

/// The commands of this module with a typed input.
pub(crate) const TYPED: &[Typed] = &[Typed::of::<Cablegoto>()];

/// Opens (or fronts) the page of the other end of a cable reference, centres the view on it and selects its
/// point. Records nothing; works on a read-only project.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CablegotoParams {
    /// A reference end.
    pub reference: RepresentationId,
}

/// `cablegoto`'s answer: where the view went.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct CablegotoReply {
    /// The other end's page.
    pub page: PageId,
    /// The page's document in the session.
    pub document: u64,
    /// The other end.
    pub reference: RepresentationId,
    /// Its Point item, selected.
    pub item: ItemId,
    /// What to tell the person.
    pub message: String,
}
impl Reply for CablegotoReply {}

/// `cablegoto`: go to a reference's other end.
pub enum Cablegoto {}
impl Request for Cablegoto {
    const ID: &'static str = "cablegoto";
    type Params = CablegotoParams;
    type Reply = CablegotoReply;
}

impl Command for Cablegoto {
    fn run(params: CablegotoParams, s: &mut Session) -> Result<CablegotoReply, CmdError> {
        let (uid, there, opened) = in_any_page(s, |p, pg| {
            let there = rules::other_end(p.ledger.document(), params.reference)?;
            let opened = p.pages.get(&there.page).and_then(|v| v.uid).is_none();
            let uid = p.open_page(pg, there.page).map_err(CmdError::refused)?;
            Ok((uid, there, opened))
        })?;
        if opened {
            let _ = s.zoom_extents();
        }
        if let Ok(st) = s.state_mut() {
            let height = st.view().height;
            let _ = st.set_view(cadcraft_engine::View { center: cadcraft_engine::geom::Vec2::new(there.at.x, there.at.y), height, twist: 0.0 });
        }
        let handle = in_any_page(s, |p, _| Ok(p.pages.get(&there.page).and_then(|v| v.map.item(there.item))))?;
        if let Some(h) = handle {
            s.set_selection(vec![h]);
        }
        Ok(CablegotoReply { page: there.page, document: uid, reference: there.reference, item: there.item, message: there.message })
    }
}
