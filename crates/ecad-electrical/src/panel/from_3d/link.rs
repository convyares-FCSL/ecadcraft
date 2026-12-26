//! `paneldetach` and `panelfollow`: whether an enclosure's panel follows its 3D design.
//!
//! # Semantics
//! - Each changes the link alone, as one undo step: every device, run, picture and what 3D last said stay as they are.
//! - A panel that took no drawing from 3D has no link to change: refused. One that is so already records nothing.
//! - After Follow the next update compares with what 3D last said, so it shows every difference made in between.

use ecad_model::objects::panel::in_3d::{EnclosureIn3d, LinkTo3d};
use ecad_model::{EnclosureId, Op};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::commands::request::{Reply, Request};
use crate::commands::run::{Cx, Generic, Outcome};
use crate::error::CmdError;
use crate::panel::checks::code;
use crate::panel::exchange::enclosure_of;

/// Detaches a panel from its 3D design (`{location | enclosure}`). One transaction.
///
/// Everything stays as it is, pictures included. Update from 3D is refused until `panelfollow`.
#[derive(Serialize, Deserialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
pub struct PaneldetachParams {
    /// The enclosure's location, by its code (`+CP1`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub location: Option<String>,
    /// The enclosure, by its id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enclosure: Option<EnclosureId>,
}

/// Lets a detached panel follow its 3D design again (`{location | enclosure}`). One transaction.
///
/// It changes nothing on the panel: the next `panelfrom3d` shows every difference.
#[derive(Serialize, Deserialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
pub struct PanelfollowParams {
    /// The enclosure's location, by its code (`+CP1`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub location: Option<String>,
    /// The enclosure, by its id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enclosure: Option<EnclosureId>,
}

/// What `paneldetach` and `panelfollow` answer.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct PanelLinkReply {
    pub enclosure: EnclosureId,
    /// Whether the panel follows its 3D design now.
    pub link: LinkTo3d,
    /// False when it was so already: nothing was recorded.
    pub changed: bool,
    pub message: String,
}
impl Reply for PanelLinkReply {}

/// `paneldetach`: the panel stays as it is.
pub enum Paneldetach {}
impl Request for Paneldetach {
    const ID: &'static str = "paneldetach";
    type Params = PaneldetachParams;
    type Reply = PanelLinkReply;
}

impl Generic for Paneldetach {
    const TITLE: &'static str = "Detach from 3D";

    fn run(p: PaneldetachParams, cx: &mut Cx<'_>) -> Result<Outcome<PanelLinkReply>, CmdError> {
        set(cx, p.location.as_deref(), p.enclosure, LinkTo3d::Detached)
    }
}

/// `panelfollow`: updates from 3D are taken again.
pub enum Panelfollow {}
impl Request for Panelfollow {
    const ID: &'static str = "panelfollow";
    type Params = PanelfollowParams;
    type Reply = PanelLinkReply;
}

impl Generic for Panelfollow {
    const TITLE: &'static str = "Follow 3D";

    fn run(p: PanelfollowParams, cx: &mut Cx<'_>) -> Result<Outcome<PanelLinkReply>, CmdError> {
        set(cx, p.location.as_deref(), p.enclosure, LinkTo3d::Follows)
    }
}

fn set(cx: &Cx<'_>, location: Option<&str>, enclosure: Option<EnclosureId>, link: LinkTo3d) -> Result<Outcome<PanelLinkReply>, CmdError> {
    let id = enclosure_of(cx.doc, location, enclosure)?;
    let before = cx.doc.enclosures().get(&id).ok_or(CmdError::refused("No such enclosure."))?;
    let at = code(cx.doc, before);
    let Some(said) = &before.in_3d else {
        return Err(CmdError::refused(format!("The panel of {at} has taken no drawing from 3D, so it has no link to one.")));
    };
    let reply = |changed: bool, message: String| PanelLinkReply { enclosure: id, link, changed, message };
    if said.link == link {
        let message = match link {
            LinkTo3d::Follows => format!("The panel of {at} follows 3D already."),
            LinkTo3d::Detached => format!("The panel of {at} is detached from 3D already."),
        };
        return Ok(Outcome::answer(reply(false, message)).echo_message());
    }
    let (label, message) = match link {
        LinkTo3d::Follows => (
            format!("{at} follows 3D again"),
            format!("The panel of {at} follows 3D again. Nothing on it changed; the next update shows every difference."),
        ),
        LinkTo3d::Detached => (format!("Detach {at} from 3D"), format!("Detached the panel of {at} from 3D. Everything on it stays as it is.")),
    };
    let after = ecad_model::Enclosure { in_3d: Some(Box::new(EnclosureIn3d { link, ..(**said).clone() })), ..before.clone() };
    Ok(Outcome::edit(label, vec![Op::ModifyEnclosure { id, before: before.clone(), after }], reply(true, message)).echo_message())
}
