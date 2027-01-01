//! `deviceoutline`: a frame round what belongs to one device on a page. What an outline is and shows is [`crate::locations::outlines`]; the
//! click-based form is the engine's.

use ecad_model::objects::aid::DeviceOutline;
use ecad_model::{Aid, AidId, DeviceId, Document, IdAllocator, ItemId, PageId, RepresentationId};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::commands::input::{Bounded, Point};
use crate::commands::run::{Cx, Generic, Outcome, Reply, Request};
use crate::devices::commands::place::project_target;
use crate::error::CmdError;
use crate::locations::{Framed, Planned, outlines, plan_frame, plan_frame_of};
use crate::reports::commands::boxes::{Shape, rectangle};

/// The outline of a device: a frame round what belongs to it on a page (a drive drawn in pieces, a PLC card's channels),
/// carrying its tag. It adds no device and no symbol. Name the device by `device` or `tag`, and give exactly one of
/// `corners`, `points` and `item`. One transaction.
#[derive(Serialize, Deserialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
pub struct DeviceoutlineParams {
    /// The device it goes round.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device: Option<DeviceId>,
    /// The device's tag instead: "-T01".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tag: Option<String>,
    /// Two opposite corners [[x, y], [x, y]].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub corners: Option<Bounded<Point, 2, 2>>,
    /// A closed outline [[x, y], …].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub points: Option<Bounded<Point, 0, { crate::locations::MAX_VERTICES }>>,
    /// A closed polyline to take the outline from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub item: Option<ItemId>,
    /// The page (default: the active page).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page: Option<PageId>,
}

/// What `deviceoutline` answers.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct DeviceoutlineReply {
    /// The outline's aid.
    pub aid: AidId,
    /// Its representation.
    pub representation: RepresentationId,
    /// Its frame's item.
    pub item: ItemId,
    /// The device it goes round.
    pub device: DeviceId,
    /// What was done, in words.
    pub message: String,
}
impl Reply for DeviceoutlineReply {}

/// `deviceoutline`.
pub enum Deviceoutline {}
impl Request for Deviceoutline {
    const ID: &'static str = "deviceoutline";
    type Params = DeviceoutlineParams;
    type Reply = DeviceoutlineReply;
}

impl Generic for Deviceoutline {
    const TITLE: &'static str = "Device Outline";

    fn run(p: DeviceoutlineParams, cx: &mut Cx<'_>) -> Result<Outcome<DeviceoutlineReply>, CmdError> {
        let shape = Shape::given(p.corners, p.points, p.item)?;
        let device = device_named(cx.doc, p.device, p.tag.as_deref())?;
        let page = p.page.or(cx.page).ok_or(CmdError::refused("no active page"))?;
        let planned = plan(cx.doc, cx.ids, page, device, shape)?;
        let label = format!("Outline of {}", outlines::device_words(cx.doc, device));
        let reply = DeviceoutlineReply { aid: planned.aid, representation: planned.rep, item: planned.item, device, message: format!("{label}.") };
        Ok(Outcome::edit(label, planned.ops, reply))
    }
}

/// The device a person named: by its id, or by its tag as typed.
///
/// # Errors
/// Neither or both given, no such device, or a tag that no device has.
pub fn device_named(doc: &Document, device: Option<DeviceId>, tag: Option<&str>) -> Result<DeviceId, CmdError> {
    match (device, tag) {
        (Some(c), None) if doc.devices().contains_key(&c) => Ok(c),
        (Some(_), None) => Err(CmdError::NotFound(ecad_model::Noun::Device)),
        (None, Some(t)) => match project_target(doc, None, Some(t))? {
            (Some(c), _) => Ok(c),
            (None, _) => Err(CmdError::refused(format!("There is no device {}.", t.trim()))),
        },
        _ => Err(CmdError::input("give the device as `device` (its id) or `tag`")),
    }
}

/// The ops that draw the outline `shape` of device `device` on `page`.
///
/// # Errors
/// As [`crate::locations::plan_frame`] and [`crate::locations::plan_frame_of`].
fn plan(doc: &Document, ids: &mut IdAllocator, page: PageId, device: DeviceId, shape: Shape) -> Result<Planned, CmdError> {
    let framed = Framed { aid: Aid::Outline(DeviceOutline { device, label: None }), role: ecad_model::Role::DeviceOutline, first: Vec::new() };
    match shape {
        Shape::Corners(a, b) => plan_frame(doc, ids, page, rectangle(a, b), framed),
        Shape::Points(v) => plan_frame(doc, ids, page, v, framed),
        Shape::Item(i) => plan_frame_of(doc, ids, i, framed),
    }
}
