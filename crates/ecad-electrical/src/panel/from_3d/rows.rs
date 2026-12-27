//! The Checks rows of a panel that took a drawing from 3D: what differs from it, what the last update left out, the devices whose
//! picture is of another size, and the part views the file has lost.
//!
//! # Semantics
//! - They are worked out from the records alone: what ECAD says now beside what 3D last said (`in_3d`). The 3D program's file is not
//!   read, so a drawing sent and not taken yet has no row.
//! - `differs-from-3d` and `left-out-of-3d-update` are one row for each enclosure. The first names each device, run, cut-out and fitted plate with
//!   what differs, and the enclosure itself; a detached panel has none, since it is meant to differ.
//! - An ignored row stays ignored while it says the same of the same things. Another device in it, or another difference of one, is
//!   another finding.
//! - Which views are lost is what the engine found ([`crate::checks::images::LostImages`]).

use ecad_model::objects::panel::in_3d::{ItemIn3d, LinkTo3d, OtherFace, WhyLeftOut};
use ecad_model::objects::panel::{PanelItemKind, PanelPlacement, Size2};
use ecad_model::{DeviceId, Document, Enclosure, EnclosureId};

use super::{Placed as _, device_place, ecad_run, place_in_3d, run_in_3d, same, same_front, same_pt, same_shape, same_size, shape_to_take};
use crate::checks::images::LostImages;
use crate::checks::{About, Check, CheckSource, Fill, Fix, Key, Kind, Object, Scope, Sentence};
use crate::devices::tags::tag_words;
use crate::panel::checks::{code, run_names};
use crate::panel::{Footprint, footprint_size, footprints, page_of};

/// The most things a row names; the rest are counted.
const NAMED: usize = 10;

/// The rows that follow from the records, as a whole-project source of the Checks list.
pub(crate) struct From3dRows;

impl CheckSource for From3dRows {
    fn key(&self) -> Key {
        Key::From3d
    }
    fn touched(&self, scope: &Scope) -> bool {
        scope.panel
    }
    fn checks(&self, doc: &Document, _registry: &ecad_model::registry::data::Registry, _look: &dyn ecad_model::look::Look) -> Vec<Check> {
        let mut out = Vec::new();
        for (e, enc) in doc.enclosures().iter().filter(|(_, enc)| enc.in_3d.is_some()) {
            out.extend(differs(doc, *e, enc));
            out.extend(left_out(doc, *e, enc));
            out.extend(old_pictures(doc, *e));
        }
        out
    }
}

/// Why something in the 3D design is not on the panel, or is drawn plainer than asked, in words that are translated.
pub fn reason(why: WhyLeftOut) -> Fill {
    Fill::Word(match why {
        WhyLeftOut::NoDevice => "no device assigned",
        WhyLeftOut::OnFace(OtherFace::Left) => "on the left side",
        WhyLeftOut::OnFace(OtherFace::Right) => "on the right side",
        WhyLeftOut::OnFace(OtherFace::Top) => "on the top",
        WhyLeftOut::OnFace(OtherFace::Bottom) => "on the bottom",
        WhyLeftOut::OffFace => "on no face",
        WhyLeftOut::BehindDoor => "behind the door",
        WhyLeftOut::UsedTwice => "one device on two parts",
        WhyLeftOut::NotInProject => "not in the project",
        WhyLeftOut::OtherEnclosure => "not in this enclosure now",
        WhyLeftOut::TooHeavy => "too heavy to draw in detail",
        WhyLeftOut::UnknownProfile => "unknown rail profile",
    })
}

/// Whether footprint `f`'s picture from 3D is of the size its device has; `None` for one with no picture. One of another size is drawn as
/// a plain rectangle.
pub fn picture_fits(doc: &Document, f: &Footprint) -> Option<bool> {
    let picture = f.place.in_3d.as_ref()?.shape?.picture;
    Some(same_front(&picture.fits, &footprint_size(doc, f.device).size))
}

/// Whether two footprints that both came from 3D stand one before the other, so that they do not meet though one covers the other.
pub(crate) fn clear_in_depth(a: &PanelPlacement, b: &PanelPlacement) -> bool {
    let reach = |p: &PanelPlacement| {
        let d = p.in_3d.as_ref().filter(|d| d.face == p.face)?;
        let s = d.shape?;
        Some((s.front.0 - s.size.depth?.0, s.front.0))
    };
    // Parts that touch are clear of each other.
    reach(a).zip(reach(b)).is_some_and(|(a, b)| a.1.min(b.1) - a.0.max(b.0) <= super::SAME_MM)
}

/// `names`, the first [`NAMED`] of them and how many more; all of them are part of the finding.
fn listed(mut names: Vec<Sentence>) -> Fill {
    if names.len() <= NAMED {
        return Fill::Saids(names);
    }
    let rest = names.split_off(NAMED);
    let more = rest.iter().fold(Sentence::new("{n} more").with("n", rest.len()), |s, r| s.also(r.clone()));
    names.push(more);
    Fill::Saids(names)
}

/// A row about enclosure `e`. While the panel follows 3D its button is the update.
fn row(doc: &Document, e: EnclosureId, kind: Kind, said: Sentence) -> Check {
    let follows = doc.enclosures().get(&e).and_then(|x| x.in_3d.as_ref()).is_some_and(|s| s.link == LinkTo3d::Follows);
    Check { kind, page: page_of(doc, e), at: None, object: Object::Enclosure(e), said, fix: follows.then_some(Fix::UpdateFrom3d(e)) }
}

/// The footprints on enclosure `e`'s page, by tag.
fn by_tag(doc: &Document, e: EnclosureId) -> Vec<(String, Footprint)> {
    let mut found: Vec<_> = footprints(doc, e).into_iter().map(|f| (tag_words(doc, f.device), f)).collect();
    found.sort_by(|a, b| crate::locations::natural_cmp(&a.0, &b.0).then(a.1.device.cmp(&b.1.device)));
    found
}

fn device(tag: &str, d: DeviceId) -> Fill {
    Fill::name(About::Device(d), tag)
}

/// What of a footprint is not as 3D last said it.
fn of_footprint(doc: &Document, f: &Footprint) -> Vec<&'static str> {
    let Some(said) = f.place.in_3d.as_deref() else { return Vec::new() };
    let mut out = Vec::new();
    if !device_place(&f.place).same(&place_in_3d(said)) {
        out.push("place");
    }
    let dev = doc.devices().get(&f.device);
    let own = dev.and_then(|d| d.datasheet.size);
    let is_as_said = said.shape.is_none_or(|s| {
        let (size, behind) = shape_to_take(doc, f.device, s.size, s.front, (said.face, f.place.rail.is_some()), own);
        let own_behind = dev.and_then(|d| d.datasheet.behind);
        own.is_some_and(|o| same_size(&o, &size)) && behind.is_none_or(|b| own_behind.is_some_and(|o| same(o, b)))
    });
    if !is_as_said {
        out.push("size");
    }
    let part = dev.and_then(|d| d.main.as_ref()).and_then(|m| m.manufacturer_part_no.as_ref());
    if said.part_no.is_some() && said.part_no.as_ref() != part {
        out.push("part");
    }
    out
}

/// What of a rail, trunking run, cut-out or fitted plate is not as 3D last said it.
fn of_item(it: &ecad_model::PanelItem) -> Vec<&'static str> {
    let Some(said) = &it.in_3d else { return Vec::new() };
    let mut out = Vec::new();
    if let (Some(ours), Some((place, length, part_no))) = (ecad_run(it), run_in_3d(said)) {
        let made_alike = match (&it.kind, said) {
            (PanelItemKind::Rail { profile, .. }, ItemIn3d::Rail { profile: theirs, .. }) => profile == theirs,
            (PanelItemKind::Trunking { width, depth, style, .. }, ItemIn3d::Trunking { width: w, depth: d, style: s, .. }) => {
                same(*width, *w) && same(*depth, *d) && style == s
            }
            _ => true,
        };
        out.extend((!ours.place.same(&place)).then_some("place"));
        out.extend((!same(ours.length, length)).then_some("length"));
        out.extend((!made_alike).then_some("type or size"));
        out.extend((part_no.is_some() && part_no != ours.part_no).then_some("part"));
    } else if let (PanelItemKind::CutOut { at, shape }, ItemIn3d::CutOut { face, at: there, shape: theirs }) = (&it.kind, said) {
        out.extend((it.face != *face || !same_pt(at, there)).then_some("place"));
        out.extend((!same_shape(shape, theirs)).then_some("size"));
    } else if let (PanelItemKind::FittedPlate { at, size, part, .. }, ItemIn3d::FittedPlate { face, at: there, size: theirs, part_no }) =
        (&it.kind, said)
    {
        out.extend((it.face != *face || !same_pt(at, there)).then_some("place"));
        out.extend((!same_front(size, theirs)).then_some("size"));
        out.extend((part_no.is_some() && *part_no != part.manufacturer_part_no).then_some("part"));
    }
    out
}

/// What of the enclosure itself is not as 3D last said it.
fn of_enclosure(enc: &Enclosure) -> Vec<&'static str> {
    let Some(said) = &enc.in_3d else { return Vec::new() };
    let mut out = Vec::new();
    if !same_front(&enc.size.front(), &said.size.front()) || !same(enc.size.depth, said.size.depth) {
        out.push("the enclosure");
    }
    if !same_front(&enc.plate, &said.plate.size) {
        out.push("the plate");
    }
    let alike = |a: Option<Size2>, b: Option<Size2>| a.zip(b).map_or(a.is_none() && b.is_none(), |(a, b)| same_front(&a, &b));
    // A door 3D does not have is ECAD's own: an update does not ask about it either.
    if said.door.is_some() && !alike(enc.door, said.door.map(|d| d.size)) {
        out.push("the door");
    }
    if said.room.is_some_and(|r| enc.door.is_some() && !enc.room.is_some_and(|o| same(o, r))) {
        out.push("plate to door");
    }
    out
}

fn differs(doc: &Document, e: EnclosureId, enc: &Enclosure) -> Option<Check> {
    enc.in_3d.as_ref().filter(|s| s.link == LinkTo3d::Follows)?;
    let named = |who: Fill, what: Vec<&'static str>| {
        (!what.is_empty()).then(|| Sentence::new("{who} ({what})").with("who", who).with("what", Fill::Words(what)))
    };
    let mut names: Vec<Sentence> = of_enclosure(enc).into_iter().filter_map(|w| named(Fill::Word(w), vec!["size"])).collect();
    let runs = run_names(doc, e);
    names.extend(runs.iter().filter_map(|(id, n)| named(Fill::name(About::PanelItem(*id), n.lower()), of_item(doc.panel_items().get(id)?))));
    let cut_outs = doc.panel_items().iter().filter(|(_, it)| it.enclosure == e && matches!(it.kind, PanelItemKind::CutOut { .. }));
    names.extend(cut_outs.filter_map(|(id, it)| named(Fill::name(About::PanelItem(*id), Fill::Word("a cut-out")), of_item(it))));
    names.extend(by_tag(doc, e).iter().filter_map(|(tag, f)| named(device(tag, f.device), of_footprint(doc, f))));
    if names.is_empty() {
        return None;
    }
    let said = Sentence::new("{code} is not as in 3D: {list}").with("code", Fill::own(code(doc, enc))).with("list", listed(names));
    Some(row(doc, e, Kind::DiffersFrom3d, said))
}

fn left_out(doc: &Document, e: EnclosureId, enc: &Enclosure) -> Option<Check> {
    let of = &enc.in_3d.as_ref()?.left_out;
    if of.is_empty() {
        return None;
    }
    let names = of.iter().map(|l| Sentence::new("{name} ({why})").with("name", l.name.as_str()).with("why", reason(l.why))).collect();
    let said = Sentence::new("The last update of {code} from 3D left out: {list}");
    Some(row(doc, e, Kind::LeftOutOf3dUpdate, said.with("code", Fill::own(code(doc, enc))).with("list", listed(names))))
}

fn old_pictures(doc: &Document, e: EnclosureId) -> Vec<Check> {
    let old = by_tag(doc, e).into_iter().filter(|(_, f)| picture_fits(doc, f) == Some(false));
    old.map(|(tag, f)| Check {
        object: Object::Device(f.device),
        // Its row goes to the device: an update puts it right only once 3D has sent the new size.
        fix: None,
        ..row(
            doc,
            e,
            Kind::PictureOutOfDate,
            Sentence::new("{tag} is drawn as a rectangle: its size changed since its picture was taken in 3D").with("tag", Fill::own(tag)),
        )
    })
    .collect()
}

/// One row for each enclosure with a part view in `lost`, naming what it was the picture of.
pub(crate) fn lost_views(doc: &Document, lost: &LostImages) -> Vec<Check> {
    if lost.is_empty() {
        return Vec::new();
    }
    let of = |(e, enc): (&EnclosureId, &Enclosure)| {
        let said = enc.in_3d.as_ref()?;
        let sheets = [(Some(said.plate), "the plate"), (said.door, "the door")];
        let mut names: Vec<Sentence> =
            (sheets.iter()).filter(|(s, _)| s.is_some_and(|s| lost.contains_key(&s.view))).map(|(_, w)| Sentence::subject(Fill::Word(w))).collect();
        let gone = |f: &Footprint| f.place.in_3d.as_ref().and_then(|d| d.shape).is_some_and(|s| lost.contains_key(&s.picture.view));
        names.extend(by_tag(doc, *e).iter().filter(|(_, f)| gone(f)).map(|(tag, f)| Sentence::subject(device(tag, f.device))));
        if names.is_empty() {
            return None;
        }
        let said = Sentence::new("Pictures from 3D missing or damaged in the file, on {code}: {list}. Update from 3D puts them back");
        Some(row(doc, *e, Kind::ViewLost, said.with("code", Fill::own(code(doc, enc))).with("list", listed(names))))
    };
    doc.enclosures().iter().filter_map(of).collect()
}

/// Every part view the project names.
pub fn views(doc: &Document) -> std::collections::BTreeSet<ecad_model::objects::underlay::AssetHash> {
    let of_enclosures = doc.enclosures().values().filter_map(|e| e.in_3d.as_ref()).flat_map(|s| s.views());
    let placed = doc.representations().values().filter_map(|r| if let ecad_model::Form::Footprint(p) = &r.form { p.in_3d.as_ref() } else { None });
    of_enclosures.chain(placed.filter_map(|d| Some(d.shape?.picture.view))).collect()
}
