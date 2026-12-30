//! A device's outline: the frame round what belongs to one device on a page, such as a drive drawn in pieces or a PLC card's
//! channels.
//!
//! # Semantics
//! - It is a drawing aid ([`ecad_model::Aid::Outline`]) naming the device, drawn as one closed polyline with role
//!   [`ecad_model::Role::DeviceOutline`]. It is no symbol of the device: nothing counts it, numbers it or refers to it.
//! - The person chooses the device; what stands inside does not decide it, and is not checked against it.
//! - Its label is the device's tag as a symbol at the frame's first corner would show it ([`super::shown_tag`]); `?` once
//!   the device is gone.
//!
//! This module only plans ops; the command is [`super::commands::outlines`].

use ecad_model::objects::aid::DeviceOutline;
use ecad_model::{
    Aid, AidId, DeviceId, Document, Form, IdAllocator, ItemId, ItemKind, Op, PageId, Primitive, Pt, Representation, RepresentationId, Subject,
};

use super::{BoxCache, BoxLabelText, Framed, Planned, UNSAID, placed_label, plan_frame, plan_frame_of};
use crate::CmdError;
use crate::reports::commands::boxes::{Shape, rectangle};

/// The key of the device an outline goes round (`setprop {aids}`).
pub(crate) const DEVICE_KEY: &str = "device";

/// One device's outline on a page.
#[derive(Debug, Clone, PartialEq)]
pub struct Outline {
    pub aid: AidId,
    pub rep: RepresentationId,
    pub item: ItemId,
    pub page: PageId,
    pub device: DeviceId,
    pub vertices: Vec<Pt>,
    /// Where its label sits (`None`: inside its top-left corner, upright).
    pub label: Option<ecad_model::BoxLabel>,
}

/// The outline aid `a` is, when it is one.
pub fn outline_values(doc: &Document, a: AidId) -> Option<&DeviceOutline> {
    doc.aids().get(&a).and_then(Aid::as_outline)
}

/// The outline representation `r` (`rid`) stands for, if it is one that can be drawn.
pub fn outline_of_rep(doc: &Document, rid: RepresentationId, r: &Representation) -> Option<Outline> {
    let Subject::Aid(aid) = r.subject else { return None };
    if r.form != Form::Drawn || r.role != ecad_model::Role::DeviceOutline {
        return None;
    }
    let values = outline_values(doc, aid)?;
    let item = *r.items.first()?;
    let vertices = match &doc.items().get(&item)?.kind {
        ItemKind::Primitive(Primitive::Polyline { vertices, closed: true, .. }) => vertices.clone(),
        _ => return None,
    };
    if vertices.len() < 3 || vertices.iter().any(|v| !v.is_finite()) {
        return None;
    }
    Some(Outline { aid, rep: rid, item, page: r.page, device: values.device, vertices, label: values.label })
}

/// Every device's outline on `page` (reads that page's representations only).
pub fn outlines_on(doc: &Document, page: PageId) -> Vec<Outline> {
    doc.representations_on(page).filter_map(|(rid, r)| outline_of_rep(doc, rid, r)).collect()
}

/// Device `c` in words: its tag, or `?` when it is gone.
pub fn device_words(doc: &Document, c: DeviceId) -> String {
    if doc.devices().contains_key(&c) { crate::devices::tags::tag_words(doc, c) } else { UNSAID.into() }
}

/// The label of outline `o` as drawn.
pub fn drawn_label(doc: &Document, o: &Outline) -> BoxLabelText {
    let tag = crate::devices::tags::tag_shown_of(doc, o.device).filter(|_| doc.devices().contains_key(&o.device));
    let text = match (tag, doc.representations().get(&o.rep)) {
        (Some(tag), Some(r)) => super::full_tag(doc, o.device, r, &tag, Default::default(), &mut BoxCache::default()),
        (Some(tag), None) => tag,
        (None, _) => UNSAID.into(),
    };
    placed_label(o.rep, text, &o.vertices, o.label)
}

/// The device a person named: by its id, or by its tag as typed.
///
/// # Errors
/// Neither or both given, no such device, or a tag that no device has.
pub fn device_named(doc: &Document, device: Option<DeviceId>, tag: Option<&str>) -> Result<DeviceId, CmdError> {
    match (device, tag) {
        (Some(c), None) if doc.devices().contains_key(&c) => Ok(c),
        (Some(_), None) => Err(CmdError::NotFound(ecad_model::Noun::Device)),
        (None, Some(t)) => match crate::devices::commands::place::project_target(doc, None, Some(t))? {
            (Some(c), _) => Ok(c),
            (None, _) => Err(CmdError::refused(format!("There is no device {}.", t.trim()))),
        },
        _ => Err(CmdError::input("give the device as `device` (its id) or `tag`")),
    }
}

/// The ops that draw the outline `shape` of device `device` on `page`.
///
/// # Errors
/// As [`super::plan_frame`] and [`super::plan_frame_of`].
pub(crate) fn plan(doc: &Document, ids: &mut IdAllocator, page: PageId, device: DeviceId, shape: Shape) -> Result<Planned, CmdError> {
    let framed = Framed { aid: Aid::Outline(DeviceOutline { device, label: None }), role: ecad_model::Role::DeviceOutline, first: Vec::new() };
    match shape {
        Shape::Corners(a, b) => plan_frame(doc, ids, page, rectangle(a, b), framed),
        Shape::Points(v) => plan_frame(doc, ids, page, v, framed),
        Shape::Item(i) => plan_frame_of(doc, ids, i, framed),
    }
}

/// The op that makes outline `a` go round `device`; `None` when it does already or is no outline.
pub(crate) fn device_op(doc: &Document, a: AidId, device: DeviceId) -> Option<Op> {
    let before = doc.aids().get(&a)?;
    let o = before.as_outline()?;
    let after = Aid::Outline(DeviceOutline { device, ..*o });
    (after != *before).then(|| Op::ModifyAid { id: a, before: before.clone(), after })
}
