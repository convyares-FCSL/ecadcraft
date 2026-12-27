//! `panelbusbar`: lays a comb busbar across the devices side by side on one rail, or changes how one lies.
//!
//! # Semantics
//! - A comb busbar clips into its devices and is not fixed to the rail. It is a device, in the circuit and on the panel alike: the
//!   panel item only says where it lies. Its tag, size and part are typed on the device.
//! - One busbar lies in one place. Laying one that lies already moves it; a second bar is a second tag.
//! - A new one takes the next busbar tag and the enclosure's location. A busbar with no location gets the enclosure's; one with another
//!   keeps it, and the answer says so.
//! - Nothing here is worked out and stored: Auto ends, the length and the devices spanned are read where they are used.

use ecad_model::objects::panel::{BusbarEdge, BusbarEnds};
use ecad_model::{DeviceId, DeviceType, Document, EnclosureId, Noun, Op, PanelItem, PanelItemId, PanelItemKind};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::footprints::{device_of, propose_here, tag, with_proposal};
use super::items::{PanelItemReply, finish_carrying, needs, noted_reply, target, wrong_kind};
use crate::commands::input::nullable;
use crate::commands::request::Request;
use crate::commands::run::{Cx, Generic, Outcome};
use crate::devices::commands::busbar::new_busbar;
use crate::error::CmdError;
use crate::panel::checks::{code, run_numbers};
use crate::panel::{busbar_ends, busbar_place, busbar_span, footprint_of};
use crate::symbols::proposals::Mode;

/// Lays a comb busbar across the devices side by side on one rail (`{device?, tag?, rail, from?, to?, edge?}`), or changes how one lies
/// (`{item | device, …}`). One transaction.
///
/// `device` is a busbar of the project, by tag or ID; with none a new one is made, tagged `tag` or the next free one. `from` and `to`
/// are the devices at its two ends, by tag or ID, both on the panel on one rail; that rail is the busbar's. Null, or a new one with
/// neither, is Auto: from the first to the last device on `rail` that the busbar's runs join. Its length is theirs and follows them.
/// `edge` is `top` (the default) or `bottom` of the devices: on an upright rail, their right or left edge.
#[derive(Serialize, Deserialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
pub struct PanelbusbarParams {
    /// The place of a laid busbar, to change.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub item: Option<PanelItemId>,
    /// The busbar: a tag or an ID.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device: Option<String>,
    /// A new busbar's tag (`-WB3`); left out: the next free one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tag: Option<String>,
    /// The rail it is on; with two ends picked, theirs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rail: Option<PanelItemId>,
    /// The device at one end: a tag or an ID (null: Auto).
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub from: Option<Option<String>>,
    /// The device at the other end: a tag or an ID (null: Auto).
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub to: Option<Option<String>>,
    /// The edge of the devices it lies on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub edge: Option<BusbarEdge>,
}

/// `panelbusbar`: a comb busbar across devices on a rail.
pub enum PanelbusbarCmd {}
impl Request for PanelbusbarCmd {
    const ID: &'static str = "panelbusbar";
    type Params = PanelbusbarParams;
    type Reply = PanelItemReply;
}

/// The rail device `d`'s footprint sits on, refused when it is not on the panel or on no rail.
fn rail_of(doc: &Document, d: DeviceId) -> Result<PanelItemId, CmdError> {
    let f = footprint_of(doc, d).ok_or_else(|| CmdError::refused(format!("{} is not on the panel; place it first.", tag(doc, d))))?;
    f.place.rail.ok_or_else(|| CmdError::refused(format!("{} is on no rail; a comb busbar lies across devices on one rail.", tag(doc, d))))
}

/// The busbar `text` names, which lies nowhere yet as a device of its own.
fn busbar_of(doc: &Document, text: &str) -> Result<DeviceId, CmdError> {
    let d = device_of(doc, text)?;
    if !doc.devices().get(&d).is_some_and(|x| matches!(x.device_type, DeviceType::Busbar(_))) {
        return Err(CmdError::refused(format!("{} is not a comb busbar.", tag(doc, d))));
    }
    if let Some(f) = footprint_of(doc, d) {
        return Err(CmdError::refused(format!("{} is already on the panel ({}); remove it there first.", tag(doc, d), f.place.face.name())));
    }
    Ok(d)
}

/// What the call makes of the ends `were` (none: a new one).
fn ends_after(doc: &Document, p: &PanelbusbarParams, were: Option<BusbarEnds>) -> Result<BusbarEnds, CmdError> {
    let (from0, to0) = match were {
        Some(BusbarEnds::Between { from, to }) => (Some(from), Some(to)),
        Some(BusbarEnds::Auto) | None => (None, None),
    };
    let one = |typed: &Option<Option<String>>, was: Option<DeviceId>| match typed {
        Some(Some(t)) => device_of(doc, t).map(Some),
        Some(None) => Ok(None),
        None => Ok(was),
    };
    match (one(&p.from, from0)?, one(&p.to, to0)?) {
        (Some(from), Some(to)) => Ok(BusbarEnds::Between { from, to }),
        (None, None) => Ok(BusbarEnds::Auto),
        _ => Err(CmdError::refused("Give both ends, `from` and `to`, or neither for Auto.")),
    }
}

/// The rail of a busbar with `ends`: the one its two devices are on, else the one `given`, else the one it `was` on.
fn rail_after(doc: &Document, ends: BusbarEnds, given: Option<PanelItemId>, was: Option<PanelItemId>) -> Result<PanelItemId, CmdError> {
    let rail = match ends {
        BusbarEnds::Auto => given.or(was).ok_or_else(|| needs("comb busbar", "`rail`, or `from` and `to`"))?,
        BusbarEnds::Between { from, to } => {
            let rail = rail_of(doc, from)?;
            if rail_of(doc, to)? != rail {
                return Err(CmdError::refused(format!(
                    "{} and {} are on different rails; a comb busbar lies across one rail.",
                    tag(doc, from),
                    tag(doc, to)
                )));
            }
            if given.is_some_and(|r| r != rail) {
                return Err(CmdError::refused(format!("{} and {} are not on that rail.", tag(doc, from), tag(doc, to))));
            }
            rail
        }
    };
    let it = doc.panel_items().get(&rail).ok_or(CmdError::NotFound(Noun::Object))?;
    if it.is_rail() { Ok(rail) } else { Err(wrong_kind("rail")) }
}

/// Where the busbar of `item` lies, in words (`on rail 1 of +CP1, from -F1 to -F3`), or that it is not drawn yet.
fn lies(doc: &Document, item: PanelItemId) -> String {
    let Some(it) = doc.panel_items().get(&item) else { return String::new() };
    let PanelItemKind::Busbar { rail, .. } = it.kind else { return String::new() };
    let cp = doc.enclosures().get(&it.enclosure).map_or_else(String::new, |e| code(doc, e));
    let rail = run_numbers(doc, it.enclosure).into_iter().find(|(r, _)| *r == rail).map_or_else(|| "a rail".to_string(), |(_, n)| n.to_lowercase());
    match busbar_ends(doc, it).filter(|_| busbar_span(doc, it).is_some()) {
        Some((from, to)) if from == to => format!("on {rail} of {cp}, along {}", tag(doc, from)),
        Some((from, to)) => format!("on {rail} of {cp}, from {} to {}", tag(doc, from), tag(doc, to)),
        None => format!("on {rail} of {cp}; it is not drawn until one of its runs is on a device there"),
    }
}

impl Generic for PanelbusbarCmd {
    const TITLE: &'static str = "Comb busbar";

    fn run(p: PanelbusbarParams, cx: &mut Cx<'_>) -> Result<Outcome<PanelItemReply>, CmdError> {
        let doc = cx.doc;
        if p.tag.is_some() && (p.item.is_some() || p.device.is_some()) {
            return Err(CmdError::refused("Give `tag` for a new comb busbar only; an existing one keeps its tag."));
        }
        let named = p.device.as_deref().map(|t| busbar_of(doc, t)).transpose()?;
        // A busbar that lies already is moved: it has one place.
        let item = match (p.item, named) {
            (Some(_), Some(_)) => return Err(CmdError::refused("Give `item` or `device`, not both.")),
            (Some(item), None) => Some(item),
            (None, Some(d)) => busbar_place(doc, d).map(|(item, _)| item),
            (None, None) => None,
        };
        let before = item.map(|id| doc.panel_items().get(&id).ok_or(CmdError::NotFound(Noun::Object))).transpose()?;
        let was = match before.map(|b| &b.kind) {
            Some(PanelItemKind::Busbar { device, rail, ends, edge }) => Some((*device, *rail, *ends, *edge)),
            Some(_) => return Err(wrong_kind("comb busbar")),
            None => None,
        };
        let ends = ends_after(doc, &p, was.map(|w| w.2))?;
        let rail = rail_after(doc, ends, p.rail, was.map(|w| w.1))?;
        let edge = p.edge.or(was.map(|w| w.3)).unwrap_or_default();
        let on = doc.panel_items().get(&rail).ok_or(CmdError::NotFound(Noun::Object))?;
        let enc = doc.enclosures().get(&on.enclosure).ok_or(CmdError::NotFound(Noun::Object))?;

        let mut ops = Vec::new();
        let (device, shown) = match was.map(|w| w.0).or(named) {
            Some(d) => (d, tag(doc, d)),
            None => {
                let (id, device, shown) = new_busbar(cx, p.tag.as_deref())?;
                ops.push(Op::CreateDevice { id, device });
                (id, shown)
            }
        };
        let kind = PanelItemKind::Busbar { device, rail, ends, edge };
        if let Some(it) = before.filter(|b| b.enclosure == on.enclosure && b.face == on.face) {
            let t = target(doc, cx.ids, item, None, None)?;
            return finish_carrying(doc, cx.look, t, kind, it.note.clone(), Vec::new(), None);
        }
        let planned = propose_here(doc, &ops, device, enc, &Mode::Propose);
        ops.extend(planned.ops.iter().cloned());
        let after = PanelItem { enclosure: on.enclosure, face: on.face, kind, note: before.and_then(|b| b.note.clone()), plate: None, in_3d: None };
        let id = match (item, before) {
            (Some(id), Some(before)) => {
                ops.push(Op::ModifyPanelItem { id, before: before.clone(), after });
                id
            }
            _ => {
                let id = cx.ids.fresh();
                ops.push(Op::CreatePanelItem { id, item: after });
                id
            }
        };
        let label = format!("Lay comb busbar {shown} on {}", code(doc, enc));
        let stays = if planned.conflicts.is_empty() { String::new() } else { with_proposal(doc, String::new(), device, enc, &planned) };
        let (look, e): (_, EnclosureId) = (cx.look, on.enclosure);
        let answer = move |doc: &Document| noted_reply(doc, look, id, e, format!("Laid comb busbar {} {}.{stays}", tag(doc, device), lies(doc, id)));
        Ok(Outcome::edit_then(label, ops, answer).echo_message())
    }
}
