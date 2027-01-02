//! The rules of the cross-reference commands: where
//! `refgoto` goes, and the `mirror` value `mirrormove` writes. The listings (`references`,
//! `contacts`) are [`crate::references::devices`]'s own; each command is one definition ([`References`], [`Contacts`],
//! [`Mirrormove`]); `refgoto` is the engine's.

use ecad_model::{CableId, ContactMirror, DeviceId, Document, ItemId, Op, PageId, Pt, RepresentationId, Subject};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::commands::input::Point;
use crate::commands::run::{Access, Cx, Generic, Outcome, Pages, Reply, Request};
use crate::devices::traits::DeviceKind;
use crate::error::CmdError;
use crate::references::devices;
use crate::references::devices::index::RefIndex;
use crate::references::devices::parse::Placement;

/// Where `refgoto` goes: the page, the point to centre, the item to select, and the words.
#[derive(Debug, Clone, PartialEq)]
pub struct Jump {
    pub page: PageId,
    pub at: Pt,
    pub item: Option<ItemId>,
    pub target: RepresentationId,
    pub message: String,
}

/// From one picture of a device or a cable to the other: from a single-line page to the schematic, and back where `target` is what
/// stands for it on a single-line page. `None`: neither.
fn other_picture(doc: &Document, source: RepresentationId, target: Option<RepresentationId>) -> Result<Option<Jump>, CmdError> {
    use crate::single_line;
    let from = single_line::of_rep(doc, source).is_some();
    if !from && target.is_none_or(|t| single_line::of_rep(doc, t).is_none()) {
        return Ok(None);
    }
    let to = match (from, target) {
        (true, None) => single_line::other_picture(doc, source),
        (true, Some(t)) => Some(t).filter(|t| single_line::stands_for(doc, source) == doc.representations().get(t).map(|r| r.subject)),
        (false, t) => t.filter(|t| single_line::stands_for(doc, *t) == doc.representations().get(&source).map(|r| r.subject)),
    };
    let t = to.ok_or(CmdError::refused("It has no other picture: it is drawn on one of the two only."))?;
    let (Some(r), Some(at)) = (doc.representations().get(&t), single_line::place_of(doc, t)) else {
        return Err(CmdError::refused("the other picture cannot be located"));
    };
    let what = match (single_line::of_rep(doc, t), r.subject) {
        (Some((_, s)), _) => single_line::called(doc, s),
        (None, Subject::Device(c)) => format!("{}'s symbol", crate::devices::tags::tag_words(doc, c)),
        (None, Subject::Cable(k)) => format!("cable {}", crate::cables::cable_title(doc, k)),
        (None, Subject::Aid(_) | Subject::Wire(_) | Subject::Route(_)) => "the other picture".to_string(),
    };
    let message = format!("{}, {what}.", crate::references::cables::page_words(doc, r.page).replacen("page", "Page", 1));
    Ok(Some(Jump { page: r.page, at, item: r.items.first().copied(), target: t, message }))
}

/// `refgoto {source, target?}`: the place reference `source` (a cable reference end, a contact, a
/// coil or a continuation arrow) shows. An arrow goes to its first other end, then the next on
/// repeat (after `ring`, the place the last go-to ringed), wrapping. What is on a single-line page goes to the same device or cable in
/// the schematic, and back where `target` names it there.
///
/// # Errors
/// No such reference, one with no other end, or an other end that cannot be located.
pub fn goto(
    doc: &Document, idx: &RefIndex, source: RepresentationId, target: Option<RepresentationId>, ring: Option<(PageId, Pt)>,
) -> Result<Jump, CmdError> {
    let r = doc.representations().get(&source).ok_or(CmdError::NotFound(ecad_model::Noun::Reference))?;
    if let Some(jump) = other_picture(doc, source, target)? {
        return Ok(jump);
    }
    let arrow = matches!(idx.member(source), Some((devices::classify::Group::Continuation(_), _)));
    let none = match r.subject {
        // A lonely continuation arrow.
        Subject::Device(_) if arrow || crate::continuations::arrow(doc, source).is_some() => "This reference has no other end.",
        Subject::Device(_) => "This symbol shows no reference: its device has no coil or no contacts.",
        Subject::Cable(_) => "this reference has no other end",
        Subject::Wire(_) | Subject::Route(_) => "That is not a reference.",
        Subject::Aid(a) => match doc.aids().get(&a).map(ecad_model::Aid::kind) {
            Some(ecad_model::AidKind::Continuation) => "This reference has no other end.",
            Some(
                ecad_model::AidKind::Box
                | ecad_model::AidKind::Outline
                | ecad_model::AidKind::Cloud
                | ecad_model::AidKind::Overview
                | ecad_model::AidKind::SingleLine,
            )
            | None => "That is not a reference.",
        },
    };
    // A hand switch's block goes to its first block, a main symbol to where else the device is drawn.
    let also = match r.subject {
        Subject::Device(c) if !arrow => devices::read::also_drawn(doc, c, source),
        _ => Vec::new(),
    };
    if idx.member(source).is_none() && also.is_empty() {
        return Err(CmdError::refused(none));
    }
    let t = if arrow {
        crate::continuations::goto(doc, source, target, ring)
    } else {
        devices::read::goto_target(doc, idx, source, target).or_else(|| also.iter().copied().find(|x| target.is_none_or(|t| t == *x)))
    };
    let t = t.ok_or(CmdError::refused(none))?;
    const LOST: &str = "the other end cannot be located";
    let tr = doc.representations().get(&t).ok_or(CmdError::refused(LOST))?;
    let at = devices::classify::anchor(doc, tr)
        .or_else(|| {
            tr.items.first().and_then(|i| doc.items().get(i)).and_then(|i| match &i.kind {
                ecad_model::ItemKind::Primitive(ecad_model::Primitive::Point { at }) if at.is_finite() => Some(*at),
                _ => None,
            })
        })
        .ok_or(CmdError::refused(LOST))?;
    let mut places = devices::places::Places::new(doc);
    let place = places.text(tr.page, Some(at));
    let what = match tr.subject {
        Subject::Device(c) if also.contains(&t) => {
            let what = if crate::symbols::reps::lead(doc, c) == Some(t) { "first block" } else { "main symbol" };
            format!("{}'s {what}", crate::devices::tags::tag_words(doc, c))
        }
        Subject::Device(c) => match devices::classify::device(doc, c).head {
            Some(h) if h == t => format!("{}'s coil", crate::devices::tags::tag_words(doc, c)),
            _ => format!("{}'s contact", crate::devices::tags::tag_words(doc, c)),
        },
        Subject::Cable(k) => format!("the other end of cable {}", crate::cables::cable_title(doc, k)),
        Subject::Wire(_) | Subject::Route(_) => "the reference".into(),
        Subject::Aid(a) => match doc.aids().get(&a) {
            Some(ecad_model::Aid::Continuation { .. }) => format!("reference {}", crate::continuations::display_name(doc, a)).trim_end().to_string(),
            Some(
                ecad_model::Aid::Box(_)
                | ecad_model::Aid::Outline(_)
                | ecad_model::Aid::Cloud(_)
                | ecad_model::Aid::Overview(_)
                | ecad_model::Aid::SingleLine(_),
            )
            | None => "the reference".into(),
        },
    };
    let message = format!("{}, {what} ({place}).", crate::references::cables::page_words(doc, tr.page).replacen("page", "Page", 1));
    Ok(Jump { page: tr.page, at, item: tr.items.first().copied(), target: t, message })
}

/// The `mirror` value `mirrormove` writes on device `c`: a point `at` (page coordinates) for the
/// contact table, or a `placement`.
///
/// # Errors
/// Neither `at` nor `placement`, both, or a point too far from the coil.
pub(crate) fn mirror_for(doc: &Document, c: DeviceId, at: Option<Pt>, placement: Option<ContactMirror>) -> Result<String, CmdError> {
    let placement = match (at, placement) {
        (Some(_), Some(_)) => return Err(CmdError::input("give `at` or `placement`, not both")),
        (None, None) => return Err(CmdError::input("`at` ([x, y]) or `placement` (below, right, off) is required")),
        (None, Some(m)) => match m {
            ContactMirror::Below => Placement::Below,
            ContactMirror::Right => Placement::Right,
            ContactMirror::Off => Placement::Off,
        },
        (Some(p), None) => {
            let dev = devices::classify::device(doc, c);
            let head = dev
                .head
                .and_then(|h| doc.representations().get(&h))
                .ok_or(CmdError::refused("This device has no coil (or other head symbol) to put a table under."))?;
            let origin = devices::classify::anchor(doc, head).ok_or(CmdError::refused("This device's coil cannot be located."))?;
            let k = match doc.settings().length_unit {
                ecad_model::LengthUnit::Millimetre => 1.0,
                ecad_model::LengthUnit::Inch => 25.4,
            };
            let d = Pt::new((p.x - origin.x) * k, (p.y - origin.y) * k);
            if !(d.x.abs() <= ecad_model::objects::devices::contacts::MAX_OFFSET_MM
                && d.y.abs() <= ecad_model::objects::devices::contacts::MAX_OFFSET_MM)
            {
                return Err(CmdError::refused(format!(
                    "Put the table within {} mm of its coil.",
                    ecad_model::objects::devices::contacts::MAX_OFFSET_MM
                )));
            }
            Placement::At(d)
        }
    };
    Ok(placement.word())
}

/// What `mirrormove` records and says.
#[derive(Debug, Clone, PartialEq)]
pub struct Mirrored {
    /// Empty when the device already has that value.
    pub ops: Vec<Op>,
    /// The value written.
    pub mirror: Option<String>,
    /// What happened, in words.
    pub message: String,
}

/// `mirrormove {device, at? | placement?}`: where device `c`'s contact table goes, as one
/// `ModifyDevice` of its `contact_table`.
///
/// # Errors
/// No such component, or [`mirror_for`]'s refusals.
pub fn plan_mirrormove(doc: &Document, c: DeviceId, at: Option<Pt>, placement: Option<ContactMirror>) -> Result<Mirrored, CmdError> {
    let comp = doc.devices().get(&c).ok_or(CmdError::NotFound(ecad_model::Noun::Device))?;
    let after = mirror_for(doc, c, at, placement)?;
    let before = comp.device_type.as_contacts().and_then(|x| x.contact_table()).map(|t| Placement::of_table(t).word());
    if before.as_deref() == Some(after.as_str()) {
        return Ok(Mirrored { ops: Vec::new(), mirror: Some(after), message: String::new() });
    }
    let words = match <ContactMirror as ecad_model::Word>::parse(&after) {
        Some(ContactMirror::Off) => "is hidden".to_string(),
        Some(_) => format!("is placed {after}"),
        None => "is moved".to_string(),
    };
    let message = format!("{}'s contact table {words}.", crate::devices::tags::tag_words(doc, c));
    let who = crate::devices::tags::tag_words(doc, c);
    let table = devices::parse::table_of_typed(Some(&after))?;
    let ops = vec![Op::ModifyDevice { id: c, before: comp.clone(), after: devices::parse::with_table(comp, &who, table)? }];
    Ok(Mirrored { ops, mirror: Some(after), message })
}

// ---------------------------------------------------------------------------------------------
// The commands (generic: crate::commands::run). `refgoto` opens a page, zooms and selects, and stays
// the engine's.

/// Rows one `references` answers by default.
pub const DEFAULT_LIMIT: usize = 200;
/// Most rows one `references` answers.
pub const MAX_LIMIT: usize = 2000;

/// Cable, device and continuation references, a page at a time. Read only.
#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DeviceReferencesParams {
    /// Only this device's references.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device: Option<DeviceId>,
    /// Only this continuation arrow's other ends.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub aid: Option<ecad_model::AidId>,
    /// Only this cable's references.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cable: Option<CableId>,
    /// Only references on this page.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page: Option<PageId>,
    /// At most this many (default 200, at most 2000).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u64>,
    /// Skip this many (the `next` of the last call).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<u64>,
}

/// A device's contact table: its offer, head, placement and rows. Read only.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ContactsParams {
    /// The device.
    pub device: DeviceId,
}

/// Where a device's contact table goes: a page point (`at`) or a placement.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MirrormoveParams {
    /// The device.
    pub device: DeviceId,
    /// A page point for the table.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<Point>,
    /// Or a placement.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub placement: Option<ContactMirror>,
}

/// `references`: cable, device and continuation references.
pub enum References {}
impl Request for References {
    const ID: &'static str = "references";
    type Params = DeviceReferencesParams;
    type Reply = devices::read::ReferencesReply;
}

impl Generic for References {
    const TITLE: &'static str = "List References";
    const PAGES: Pages = Pages::Any;
    const ACCESS: Access = Access::Reads;

    fn check(p: &DeviceReferencesParams, _registry: &ecad_model::registry::data::Registry) -> Result<(), CmdError> {
        p.after.map_or(Ok(0), |n| usize::try_from(n).map_err(|_| CmdError::refused("`after` must be a number"))).map(|_| ())
    }

    fn run(p: DeviceReferencesParams, cx: &mut Cx<'_>) -> Result<Outcome<devices::read::ReferencesReply>, CmdError> {
        let limit = p.limit.map_or(DEFAULT_LIMIT, |n| usize::try_from(n).unwrap_or(MAX_LIMIT).clamp(1, MAX_LIMIT));
        let after = p.after.map_or(Ok(0), |n| usize::try_from(n).map_err(|_| CmdError::refused("`after` must be a number")))?;
        let doc = cx.doc;
        let reply = devices::read::device_references(doc, cx.derived.references(), p.device, p.aid, p.cable, p.page, limit, after)?;
        Ok(Outcome::answer(reply))
    }
}

/// `contacts`: a device's contact table.
pub enum Contacts {}
impl Request for Contacts {
    const ID: &'static str = "contacts";
    type Params = ContactsParams;
    type Reply = devices::read::ContactsReply;
}

impl Generic for Contacts {
    const TITLE: &'static str = "Device Contacts";
    const PAGES: Pages = Pages::Any;
    const ACCESS: Access = Access::Reads;

    fn run(p: ContactsParams, cx: &mut Cx<'_>) -> Result<Outcome<devices::read::ContactsReply>, CmdError> {
        Ok(Outcome::answer(devices::read::contacts_measured(cx.doc, p.device, cx.look)?))
    }
}

/// `mirrormove`'s answer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct MirrormoveReply {
    /// Whether the table moved.
    pub changed: bool,
    /// The device's placement word now (none: the project default).
    pub mirror: Option<String>,
    /// What happened, in words (none when nothing changed).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
}
impl Reply for MirrormoveReply {}

/// `mirrormove`: where a device's contact table goes.
pub enum Mirrormove {}
impl Request for Mirrormove {
    const ID: &'static str = "mirrormove";
    type Params = MirrormoveParams;
    type Reply = MirrormoveReply;
}

impl Generic for Mirrormove {
    const TITLE: &'static str = "Move Mirror Table";

    fn run(p: MirrormoveParams, cx: &mut Cx<'_>) -> Result<Outcome<MirrormoveReply>, CmdError> {
        let at = p.at.map(|a| a.0);
        let m = plan_mirrormove(cx.doc, p.device, at, p.placement)?;
        if m.ops.is_empty() {
            return Ok(Outcome::answer(MirrormoveReply { changed: false, mirror: m.mirror, message: None }));
        }
        Ok(Outcome::edit("Move contact table", m.ops, MirrormoveReply { changed: true, mirror: m.mirror, message: Some(m.message) }))
    }
}
