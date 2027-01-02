//! The texts of a PLC slot on a page: its caption, and the number, address and description of each channel drawn.

use std::collections::BTreeMap;

use ecad_model::geometry::units::Degrees;
use ecad_model::{DeviceId, Document};

use crate::plc::node::SlotKind;
use crate::plc::*;

/// The caption text of representation `r` of slot `c` at `pl`, when `r` shows the slot's body and
/// the slot is in a slot.
pub fn caption_text(
    doc: &Document, c: DeviceId, rep: ecad_model::RepresentationId, r: &ecad_model::Representation, pl: &ecad_model::Placement,
    m: &dyn ecad_model::look::Look,
) -> Option<crate::devices::texts::PageText> {
    let s = crate::devices::tags::rep_starter(doc, r)?;
    SlotKind::of_symbol(s)?;
    // A slot named by its slot number already says it on its name block.
    if slot_tag(doc, c).is_some() {
        return None;
    }
    let (value, shown) = caption(doc, c)?;
    let anchor = crate::symbols::anchors::anchors(s, crate::devices::tags::rep_definition(doc, r)?.0)
        .into_iter()
        .find(|a| a.role == crate::symbols::anchors::TextRole::Caption)?;
    let at = pl.apply(anchor.at);
    if !at.is_finite() {
        return None;
    }
    // One kind for height and style, the one `TextOf::Caption` draws in.
    let height = m.text_style(doc, crate::devices::texts::kind_of(crate::devices::texts::TextOf::Caption)).height;
    Some(crate::devices::texts::PageText {
        text: crate::devices::texts::DerivedText {
            rep,
            of: crate::devices::texts::TextOf::Caption,
            value,
            at,
            height,
            halign: ecad_model::TextHAlign::Left,
            valign: ecad_model::TextVAlign::Top,
            aci: None,
            own: None,
            kind: crate::devices::texts::kind_of(crate::devices::texts::TextOf::Caption),
            rotation: ecad_model::TextTurn::Upright,
        },
        shown,
        moved: false,
    })
}

/// The channel texts of cell `rid` (representation `r` at `pl`) of slot `c`: its
/// channel number, its address and its description (`Spare` for a drawn spare, `Not used` for one stated so), at the cell's
/// anchors, the last two in the middle of the channel's terminals (`shift`). `cache` holds the nodes' blocks for one page draw.
pub(crate) fn channel_texts(
    doc: &Document, c: DeviceId, rid: ecad_model::RepresentationId, r: &ecad_model::Representation, pl: &ecad_model::Placement,
    kept: Option<&kept::Plc>, cache: &mut BTreeMap<DeviceId, BTreeMap<DeviceId, address::Block>>, m: &dyn ecad_model::look::Look,
    shift: draw::marks::Shift,
) -> Vec<crate::devices::texts::PageText> {
    use crate::devices::texts::{DerivedText, PageText, TextOf};
    use crate::symbols::anchors::TextRole;
    let Some(s) = crate::devices::tags::rep_starter(doc, r) else { return Vec::new() };
    if channels::cell_type(s).is_none() {
        return Vec::new();
    }
    // The channel this symbol shows: its first point's.
    let shown_points = crate::devices::merge::shown_connection_points(doc, c, r);
    let Some(i) = shown_points.iter().find_map(|(t, _)| channels::point_of(doc, *t)).map(|x| x.0) else { return Vec::new() };
    let at = ecad_model::registry::Scope { component: Some(c), ..ecad_model::registry::Scope::project() };
    let on = |e: &ecad_model::registry::Entry| ecad_model::registry::resolve(doc, e, at).flag();
    let first = channels::first_number(doc, c);
    let (auto, _) = address::of_channel(doc, c, i, kept, cache);
    let (addr, _) = address::shown(doc, c, i, auto);
    let own = edit::slot_of(doc, c).and_then(|m| m.channel(i));
    let text = own.and_then(|x| x.text.as_ref()).map(ToString::to_string);
    let variable = own.and_then(|x| x.plc_variable.as_ref()).map(ToString::to_string);
    let conn = doc.connectivity();
    let used = doc.connection_points_of(c).filter(|(t, _)| channels::point_of(doc, *t).is_some_and(|x| x.0 == i)).any(|(t, _)| is_wired(conn, t));
    let word = |e| Some(crate::language::Language::of(doc).own(doc, e));
    let description = match (&text, ChannelState::of(used, text.as_deref().or(variable.as_deref()), false)) {
        (Some(t), _) => Some(t.clone()),
        (None, _) if own.is_some_and(|x| x.not_used) => word(&crate::defaults::plc::NOT_USED_TEXT),
        (None, ChannelState::Spare | ChannelState::NotUsed) => word(&crate::defaults::plc::SPARE_TEXT),
        (None, ChannelState::Used | ChannelState::Reserved) => None,
    };
    let rotated =
        ecad_model::registry::resolve(doc, &crate::defaults::plc::ROTATION, at).choice() == Some(crate::defaults::plc::SlotRotation::Quarter);
    let Some((drawn, _)) = crate::devices::tags::rep_definition(doc, r) else { return Vec::new() };
    let anchors = crate::symbols::anchors::anchors(s, drawn);
    let number_h = m.text_style(doc, ecad_model::look::TextKind::ChannelNumber).height;
    // The two text styles of their own.
    let addr_h = m.text_style(doc, ecad_model::look::TextKind::Address).height;
    let desc_h = m.text_style(doc, ecad_model::look::TextKind::ChannelText).height;
    // A cell at 180° keeps its texts upright and in their bands.
    let upside = pl.rotation.is_finite() && (Degrees::from(pl.rotation).0.rem_euclid(360.0) - 180.0).abs() < 0.5;
    let mut out = Vec::new();
    let mut push = |role: TextRole, of: TextOf, value: String, height: f64, shown: bool, horizontal: bool| {
        let Some(a) = anchors.iter().find(|x| x.role == role) else { return };
        let mut p = pl.apply(a.at);
        if !p.is_finite() {
            return;
        }
        if role != TextRole::ChannelNo {
            p.x += shift.right;
        }
        if role == TextRole::Address {
            p.y += if upside { shift.deeper } else { -shift.deeper };
        }
        let (h, v) = if horizontal && role == TextRole::ChannelText {
            let v = if upside { ecad_model::TextVAlign::Bottom } else { ecad_model::TextVAlign::Top };
            (ecad_model::TextHAlign::Center, v)
        } else if upside && role == TextRole::ChannelText {
            // Above the slot, reading upwards from 2 over its frame.
            (ecad_model::TextHAlign::Left, ecad_model::TextVAlign::Middle)
        } else if upside {
            // Turned with the cell, the anchor's sides swap: swap the alignment back. A cell turned over keeps its left and
            // right.
            let h = match a.h {
                crate::symbols::anchors::HAlign::Left if pl.mirror => ecad_model::TextHAlign::Left,
                crate::symbols::anchors::HAlign::Right if pl.mirror => ecad_model::TextHAlign::Right,
                crate::symbols::anchors::HAlign::Left => ecad_model::TextHAlign::Right,
                crate::symbols::anchors::HAlign::Centre => ecad_model::TextHAlign::Center,
                crate::symbols::anchors::HAlign::Right => ecad_model::TextHAlign::Left,
            };
            let v = match a.v {
                crate::symbols::anchors::VAlign::Bottom => ecad_model::TextVAlign::Top,
                crate::symbols::anchors::VAlign::Middle => ecad_model::TextVAlign::Middle,
                crate::symbols::anchors::VAlign::Top => ecad_model::TextVAlign::Bottom,
            };
            (h, v)
        } else {
            let h = match a.h {
                crate::symbols::anchors::HAlign::Left => ecad_model::TextHAlign::Left,
                crate::symbols::anchors::HAlign::Centre => ecad_model::TextHAlign::Center,
                crate::symbols::anchors::HAlign::Right => ecad_model::TextHAlign::Right,
            };
            let v = match a.v {
                crate::symbols::anchors::VAlign::Bottom => ecad_model::TextVAlign::Bottom,
                crate::symbols::anchors::VAlign::Middle => ecad_model::TextVAlign::Middle,
                crate::symbols::anchors::VAlign::Top => ecad_model::TextVAlign::Top,
            };
            (h, v)
        };
        out.push(PageText {
            text: DerivedText {
                rep: rid,
                of,
                value,
                at: p,
                height,
                halign: h,
                valign: v,
                aci: None,
                own: None,
                kind: crate::devices::texts::kind_of(of),
                // A channel description written across the cell reads upwards.
                rotation: if role == TextRole::ChannelText && !horizontal { ecad_model::TextTurn::Quarter } else { ecad_model::TextTurn::Upright },
            },
            shown,
            moved: false,
        });
    };
    // Shown or hidden as its own kind of text (`text.channel_number.show`, applied by the caller), apart from the pins.
    push(TextRole::ChannelNo, TextOf::ChannelNo, (i + first).to_string(), number_h, true, false);
    if let Some(a) = addr {
        push(TextRole::Address, TextOf::Address, a, addr_h, on(&crate::defaults::plc::ADDRESS_SHOW), false);
    }
    if let Some(d) = description {
        push(TextRole::ChannelText, TextOf::ChannelText, d, desc_h, true, !rotated);
    }
    out
}
