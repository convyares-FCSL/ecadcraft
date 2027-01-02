//! `refgoto`: opens the place a reference shows, so it is the
//! engine's; its interactive form is in [`crate::references::interact::devices`]. The other cross-reference commands
//! are generic ([`ecad_electrical::references::commands::devices`]).

use ecad_canvas::{CommandSpec, Session};
use ecad_electrical::CmdError;
use ecad_electrical::commands::run::{Reply, Request};
use ecad_electrical::references::commands::devices as rules;
use ecad_model::{ItemId, PageId, RepresentationId};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::commands::in_any_page;
use crate::commands::input::{Command, Typed, typed};

/// The commands of this module with a typed input.
pub(crate) const TYPED: &[Typed] = &[Typed::of::<Refgoto>()];

pub(crate) fn specs() -> Vec<CommandSpec> {
    vec![CommandSpec::new("refgoto", "Go to Reference", typed::<Refgoto>).noundo()]
}

/// Opens the place a cable reference end, a contact, a coil or a continuation arrow shows, or the other picture of what is on a
/// Single-line page: its symbol or cable in the schematic. Records nothing.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RefgotoParams {
    /// The reference clicked (a representation), or a symbol or a line of a Single-line page.
    pub source: RepresentationId,
    /// Which of its other ends, or the single-line symbol or line of `source` (default: the first, or the next after the last go-to).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<RepresentationId>,
}

/// `refgoto`'s answer: where the view went.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct RefgotoReply {
    /// The page shown.
    pub page: PageId,
    /// The page's document in the session.
    pub document: u64,
    /// The reference gone to.
    pub target: RepresentationId,
    /// Its first item, selected.
    pub item: Option<ItemId>,
    /// What to tell the person.
    pub message: String,
}
impl Reply for RefgotoReply {}

/// `refgoto`: go to the place a reference shows.
pub enum Refgoto {}
impl Request for Refgoto {
    const ID: &'static str = "refgoto";
    type Params = RefgotoParams;
    type Reply = RefgotoReply;
}

impl Command for Refgoto {
    fn run(params: RefgotoParams, s: &mut Session) -> Result<RefgotoReply, CmdError> {
        let (uid, jump, opened) = in_any_page(s, |p, pg| {
            let ring = p.display.goto_ring.map(|(page, at, _)| (page, at));
            let jump = rules::goto(p.ledger.document(), p.reference(), params.source, params.target, ring)?;
            let opened = p.pages.get(&jump.page).and_then(|v| v.uid).is_none();
            let uid = p.open_page(pg, jump.page).map_err(CmdError::from)?;
            // The go-to ring (display only, until the next change), as the Checks tab's.
            p.display.goto_ring = Some((jump.page, jump.at, ecad_electrical::checks::Severity::Note));
            Ok((uid, jump, opened))
        })?;
        if opened {
            let _ = s.zoom_extents();
        }
        if let Ok(st) = s.state_mut() {
            let height = st.view().height;
            let _ = st.set_view(ecad_canvas::View { center: ecad_canvas::geom::Vec2::new(jump.at.x, jump.at.y), height });
        }
        let page = jump.page;
        let item = jump.item;
        let handle = in_any_page(s, |p, _| Ok(item.and_then(|i| p.pages.get(&page).and_then(|v| v.map.item(i)))))?;
        if let Some(h) = handle {
            s.set_selection(vec![h]);
        }
        Ok(RefgotoReply { page: jump.page, document: uid, target: jump.target, item: jump.item, message: jump.message })
    }
}
