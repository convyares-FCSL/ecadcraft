//! The texts beside a symbol, one under the other: the tag, the description, the place of its coil, the manufacturer and
//! part number, the location and function, then the user fields.
//!
//! # Semantics
//! - The places are fixed: left of a symbol whose wires run up and down, from its top down; above one whose wires run level, so
//!   that no text lies on its own wire; where a person moved them. They never move, change side or drop a line to make room. A text that prints over another is a row in Checks.
//! - What a symbol starts with is its [`TextSet`]; a tick on the symbol, its device, its page or the project comes first.
//! - A strip's block stands once for a run of its terminals. Where some are another part than the strip's own, as its PE terminals are,
//!   the line of the part number names them too: `T4; 5: T4-PE`. A run of these alone has their part number in its place.
//! - The line of the coil's place is drawn as a reference ([`crate::references::devices::table::contact_text`]); here it
//!   only takes its room.
//!
//! This module draws nothing and stores nothing.

use std::collections::BTreeMap;

use super::*;
use crate::devices::text_place::{self, BlockPlace};
use crate::locations::{BoxCache, full_tag, places_beside};
use ecad_model::UserFieldNo;
use ecad_model::look::{Look, OwnStyle, PlaceSide, RunRule, Shown, ShownPlace, ShownText, SmallLines, TextKind, TextSet, TextStyle, TextTarget};
use ecad_model::registry::{Scope, resolve};

/// What the texts of a page's symbols read once: its location boxes, and each device's head.
#[derive(Debug, Default)]
pub(crate) struct Read {
    pub boxes: BoxCache,
    heads: BTreeMap<DeviceId, Option<RepresentationId>>,
    /// The runs of the page read last, each by its first symbol.
    runs: Option<(ecad_model::PageId, BTreeMap<RepresentationId, Vec<RepresentationId>>)>,
}

impl Read {
    /// The runs of `page` ([`text_place::runs`]).
    pub(crate) fn runs_of(&mut self, doc: &Document, page: ecad_model::PageId) -> &BTreeMap<RepresentationId, Vec<RepresentationId>> {
        let kept = self.runs.take().filter(|(of, _)| *of == page);
        &self.runs.insert(kept.unwrap_or_else(|| (page, text_place::runs(doc, page)))).1
    }
}

/// One line beside a symbol.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Line {
    pub of: TextOf,
    pub value: String,
    pub height: f64,
    pub shown: bool,
    /// A colour of its own (ACI), else ByLayer.
    pub aci: Option<u8>,
}

/// Device `c`'s own text style for `kind`, else `None` (the project's).
pub(crate) fn own_style(doc: &Document, c: DeviceId, kind: TextKind, m: &dyn Look) -> Option<OwnStyle> {
    m.own_style(doc, kind, Scope::component(c), &doc.devices().get(&c)?.properties)
}

/// The texts symbol `rid` of device `c` starts with.
pub(crate) fn text_set(doc: &Document, c: DeviceId, rid: RepresentationId, r: &Representation, read: &mut Read) -> TextSet {
    use crate::references::devices::classify::{Class, head_of, raw_class};
    if follows(doc, c, rid) {
        return TextSet::Linked;
    }
    let contact = raw_class(doc, r) == Class::Child && ecad_model::document::sheet::page_checks(doc, r.page);
    let points = contact && read.heads.entry(c).or_insert_with(|| head_of(doc, c)).is_some();
    if points { TextSet::Contact } else { TextSet::Full }
}

/// What symbol `rid` of device `c` is to the settings that show its texts.
pub(crate) fn target(doc: &Document, c: DeviceId, rid: RepresentationId, r: &Representation, read: &mut Read) -> TextTarget {
    TextTarget {
        page: Some(r.page),
        component: Some(c),
        representation: Some(rid),
        run: run_rule(doc, r),
        set: text_set(doc, c, rid, r, read),
        ..TextTarget::default()
    }
}

/// Which of its texts symbol `rep` shows, whatever says so, for the ticks of the Symbol card. The place of its coil is left out
/// where it has none to give. Turning one on or off is the narrowest level of its default, so the drawing answers alike.
pub fn shown_at(doc: &Document, rep: RepresentationId, m: &dyn Look) -> BTreeMap<ShownText, bool> {
    let mut out = BTreeMap::new();
    let Some(r) = doc.representations().get(&rep) else { return out };
    let Subject::Device(c) = r.subject else { return out };
    let mut read = Read::default();
    let target = target(doc, c, rep, r, &mut read);
    let first = target.run == RunRule::None || text_place::run_firsts(doc, r.page).contains(&rep);
    let small = m.small_lines(doc, target, first);
    let places = places_beside(doc, c, r, [small.function, small.location], &mut read.boxes);
    let place = |shown: ShownPlace, said: &Option<(String, bool)>| match shown {
        ShownPlace::Yes => true,
        ShownPlace::No => false,
        ShownPlace::Differs => said.as_ref().is_some_and(|(_, on)| *on),
    };
    let [function, location] = &places;
    for text in ShownText::AT_SYMBOL {
        let on = match text {
            ShownText::Manufacturer => small.manufacturer,
            ShownText::ManufacturerPartNo => small.part_number,
            ShownText::DeviceLocation => place(small.location, location),
            ShownText::Function => place(small.function, function),
            other if let Some(on) = user_shown(&small, other) => on,
            _ => match m.shown(doc, target, text.kind()) {
                Shown::On => true,
                Shown::Off => false,
                Shown::First => first,
            },
        };
        if text != ShownText::Reference || crate::references::devices::classify::device(doc, c).shown_by(doc, rep).is_some() {
            out.insert(text, on);
        }
    }
    out
}

/// Whether the place of symbol `r`'s coil stands in the block under its description: nobody moved it, and the project does
/// not put it at the other side.
pub(crate) fn place_in_block(doc: &Document, r: &Representation, m: &dyn Look) -> bool {
    r.texts.reference.and_then(|t| t.place).is_none() && m.place_side(doc) == PlaceSide::Under
}

/// The lines beside symbol `target` (`r`), those shown first, each group from the top down. `place`: the place of its coil,
/// where that stands among them; `first`: the symbol is the first of its run.
pub(crate) fn lines(
    doc: &Document, target: TextTarget, r: &Representation, place: Option<&str>, first: bool, read: &mut Read, m: &dyn Look,
) -> Vec<Line> {
    let Some(c) = target.component else { return Vec::new() };
    let Some(device) = doc.devices().get(&c) else { return Vec::new() };
    let shown = |kind| match m.shown(doc, target, kind) {
        Shown::On => true,
        Shown::Off => false,
        Shown::First => first,
    };
    let height = |kind| own_style(doc, c, kind, m).map_or_else(|| m.text_style(doc, kind).height, |s| s.style.height);
    // A connector symbol shows its half's tag and fields.
    let half = crate::connectors::rep_side(doc, r);
    let field = |key: &str| match half {
        Some(side @ (crate::symbols::Side::Socket | crate::symbols::Side::Plug)) => crate::connectors::half_prop(doc, c, side, key),
        Some(crate::symbols::Side::Both) => None,
        None => device.get(key).map(|v| v.trim().to_string()).filter(|v| !v.is_empty()),
    };
    // A strip's block speaks for the terminals of its run.
    let parts = match half {
        None if first => crate::terminal_strips::parts::parts_of_run(doc, c, r, || read.runs_of(doc, r.page).get(&target.representation?).cloned()),
        _ => None,
    };
    let (maker, number) = match parts {
        Some(p) => (p.manufacturer, p.manufacturer_part_no),
        None => (field("manufacturer"), field("manufacturer_part_no")),
    };
    let small = m.small_lines(doc, target, first);
    let full = crate::defaults::print::tag_form(doc, target.scope()) == crate::defaults::print::TagForm::Full;
    let mut out = Vec::new();
    let tag = match half {
        Some(side) => Some(crate::connectors::half_tag(doc, c, side)),
        None => tag_printed_of(doc, c),
    };
    if let Some(tag) = tag {
        let value = if full { full_tag(doc, c, r, &tag, [small.function, small.location], &mut read.boxes) } else { tag };
        // A provisional tag is drawn in `ecad.provisional`.
        let aci = device.is_provisional().then_some(PROVISIONAL_ACI);
        out.push(Line { of: TextOf::Tag, value, height: height(TextKind::Tag), shown: shown(TextKind::Tag) && tag_place(doc, r).shown, aci });
    }
    let mut push = |of: TextOf, value: String, shown: bool| out.push(Line { of, value, height: height(kind_of(of)), shown, aci: None });
    if let Some(value) = field("description") {
        push(TextOf::Description, value, shown(TextKind::Description));
    }
    if let Some(place) = place {
        push(TextOf::Reference, place.to_string(), true);
    }
    if let Some((value, on)) = one_line([(maker, small.manufacturer), (number, small.part_number)]) {
        push(TextOf::ManufacturerPartNo, value, on);
    }
    if !full {
        let [function, location] = places_beside(doc, c, r, [small.function, small.location], &mut read.boxes);
        let part = |x: Option<(String, bool)>| x.map_or((None, false), |(words, on)| (Some(words), on));
        if let Some((value, on)) = one_line([part(location), part(function)]) {
            push(TextOf::LocationAndFunction, value, on);
        }
    }
    for (n, on) in UserFieldNo::ALL.iter().copied().zip(small.user) {
        let value = crate::user_fields::text(&device.user, n);
        if !value.trim().is_empty() {
            push(TextOf::User(n), value.trim().to_string(), on);
        }
    }
    out.sort_by_key(|l| !l.shown);
    out
}

/// Whether user field `text` is shown, of a text that is one.
fn user_shown(small: &SmallLines, text: ShownText) -> Option<bool> {
    text.user_no().map(|n| small.user[n.index()])
}

/// How far the block of texts of symbol `rep` of device `c` stands off it, in drawing units: its own, else the project's.
pub(crate) fn offset(doc: &Document, c: Option<DeviceId>, rep: Option<RepresentationId>) -> f64 {
    let at = Scope { component: c, rep, ..Scope::project() };
    resolve(doc, &crate::defaults::text::OFFSET, at).length(doc)
}

/// Two texts on one line: those shown, or, with none shown, those there are, as a hidden line.
fn one_line(parts: [(Option<String>, bool); 2]) -> Option<(String, bool)> {
    let on = parts.iter().any(|(v, shown)| *shown && v.is_some());
    let words: Vec<String> = parts.into_iter().filter(|(_, shown)| *shown || !on).filter_map(|(v, _)| v).collect();
    (!words.is_empty()).then(|| (words.join(" "), on))
}

/// Where `lines` stand beside symbol `target` (`r`), placed at `pl` as `def`, and whether a person put them there. Hidden lines count
/// for the size only where none is shown.
pub(crate) fn stand(
    doc: &Document, target: TextTarget, r: &Representation, def: &Definition, pl: &Placement, lines: &[Line], m: &dyn Look,
) -> Option<(BlockPlace, bool)> {
    let (lo, hi) = placed_box(def, pl)?;
    let gap = offset(doc, target.component, target.representation);
    let mine = tag_place(doc, r);
    let any = lines.iter().any(|l| l.shown);
    let sized: Vec<&Line> = lines.iter().filter(|l| l.shown || !any).collect();
    let pitch = pitch(doc);
    let h = sized.iter().map(|l| pitch * l.height).sum::<f64>() - sized.last().map_or(0.0, |l| (pitch - 1.0) * l.height);
    let (level, top) = match r.subject {
        Subject::Device(c) => (lies_level(doc, c, r, def, pl), above_labels(doc, c, r, hi.y, m)),
        _ => (!vertical(pl), hi.y),
    };
    let (at, halign, valign) = match mine.place {
        Some(place) if mine.stored => text_place::placed(place, pl, lo, hi, gap)?,
        // A strip's: the tag is level with its terminal, and the other lines hang from it.
        Some(ecad_model::Place::Anchor(side)) if !level => {
            let (at, ha, va) = text_place::beside(lo, hi, side, gap);
            let first = sized.first().map_or(0.0, |l| l.height);
            if va == VAlign::Middle && mine.rotation.is_upright() { (Pt::new(at.x, at.y + first / 2.0), ha, VAlign::Top) } else { (at, ha, va) }
        }
        _ if !level => (Pt::new(lo.x - gap, hi.y), HAlign::Right, VAlign::Top),
        _ => (Pt::new((lo.x + hi.x) / 2.0, top + gap), HAlign::Center, VAlign::Bottom),
    };
    let turn = mine.rotation;
    // A turned block's box on the page: its lines side by side, as tall as its longest line.
    let (w, h) = if turn.is_upright() {
        (0.0, h)
    } else {
        let long = |l: &&Line| m.width(doc, kind_of(l.of), TextStyle { height: l.height, ..m.text_style(doc, kind_of(l.of)) }, &l.value);
        (h, sized.iter().map(long).fold(0.0, f64::max))
    };
    let rect = text_place::block_rect(at, w, h, halign, valign);
    // A turned block below its symbol ends its lines at the top of its box, next to the symbol; any other starts them at
    // the bottom.
    let place = BlockPlace { rect, halign, turn, below: rect.1.y <= lo.y + 1e-9 };
    (at.is_finite() && rect.0.is_finite()).then_some((place, mine.stored))
}

/// From the top of a line to the top of the next, as a share of its height.
fn pitch(doc: &Document) -> f64 {
    resolve(doc, &crate::defaults::text::LINE_PITCH, Scope::project()).number()
}

/// Each of `lines` with its alignment point in the block at `place`, from the first.
pub(crate) fn points(doc: &Document, place: &BlockPlace, lines: &[Line]) -> Vec<Pt> {
    let pitch = pitch(doc);
    let mut down = 0.0;
    let mut next = |l: &Line| {
        let at = place.line_at(down);
        down += pitch * l.height;
        at
    };
    lines.iter().map(&mut next).collect()
}

/// Where the place of a contact's coil stands under its description, and how it is turned: `value` as a line of the block
/// beside symbol `target` (`r`).
pub(crate) fn place_line(
    doc: &Document, target: TextTarget, r: &Representation, value: &str, read: &mut Read, m: &dyn Look,
) -> Option<(Pt, HAlign, ecad_model::TextTurn)> {
    let (def, pl) = rep_definition(doc, r)?;
    let lines = lines(doc, target, r, Some(value), target.run == RunRule::None, read, m);
    let (place, _) = stand(doc, target, r, def, &pl, &lines, m)?;
    let i = lines.iter().position(|l| l.of == TextOf::Reference)?;
    Some((*points(doc, &place, &lines).get(i)?, place.line_halign(), place.turn))
}

/// The tag of a symbol that has text places of its own and none for the location and the function: both stay with the tag,
/// where they differ from its page's or its box's.
pub(crate) fn tag_in_slot(doc: &Document, c: DeviceId, r: &Representation, read: &mut Read) -> Option<String> {
    tag_printed_of(doc, c).map(|t| full_tag(doc, c, r, &t, [ShownPlace::Differs; 2], &mut read.boxes))
}

/// Whether symbol `r` of device `c` is linked and not the leader: its tag is hidden.
pub fn follows(doc: &Document, c: DeviceId, r: RepresentationId) -> bool {
    doc.devices().get(&c).is_some_and(|d| d.symbol_links.iter().any(|l| l.follows(r)))
}
