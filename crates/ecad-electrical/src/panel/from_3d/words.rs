//! The words of an update from 3D: places, values, the lines of its plan and what the step did.
//!
//! This module excludes what is asked ([`super`]) and the reasons something is left out, which the record keeps in words of its own.

use std::collections::BTreeMap;

use ecad_model::geometry::units::{Mm, number_text};
use ecad_model::objects::devices::PartText;
use ecad_model::objects::panel::{Axis, CutOutShape, DeviceSize, Face, FacePt, QuarterTurn, Size2, Size3};
use ecad_model::objects::parts::PartLine;

use super::What;
use crate::checks::{Fill, Sentence};
use crate::panel::drawing_file::{DrawnRun, DrawnRunKind, Origin};

/// A length as a line shows it: two decimals at most, and never `-0`.
fn mm(v: Mm) -> Fill {
    let v = (v.0 * 100.0).round() / 100.0;
    Fill::rounded(if v == 0.0 { 0.0 } else { v })
}

/// `the plate, x 100, y 600 mm`.
pub(super) fn at(on: Fill, p: &FacePt) -> Sentence {
    Sentence::new("{on}, x {x}, y {y} mm").with("on", on).with("x", mm(p.x)).with("y", mm(p.y))
}

/// `rail 1, x 100, y 600 mm, turned 90°`.
pub(super) fn device_at(on: Fill, p: &FacePt, turn: QuarterTurn) -> Sentence {
    let place = at(on, p);
    if turn == QuarterTurn::R0 {
        return place;
    }
    Sentence::new("{place}, turned {turn}\u{b0}").with("place", place).with("turn", ecad_model::Word::word(turn).to_string())
}

/// `the plate, x 40, y 600 mm, vertical`: a horizontal run is not called one.
pub(super) fn run_at(on: Fill, p: &FacePt, axis: Axis) -> Sentence {
    let place = at(on, p);
    match axis {
        Axis::Horizontal => place,
        Axis::Vertical => Sentence::new("{place}, vertical").with("place", place),
    }
}

pub(super) fn length(l: Mm) -> Fill {
    Sentence::new("{length} mm").with("length", mm(l)).into()
}

pub(super) fn length_or_none(l: Option<Mm>) -> Fill {
    l.map_or(Fill::Word("not typed"), length)
}

fn times(sides: &[Mm]) -> Fill {
    let n = |v: &Mm| number_text((v.0 * 100.0).round() / 100.0, "");
    Fill::Text(sides.iter().map(n).collect::<Vec<_>>().join(" \u{d7} "))
}

pub(super) fn front(s: &Size2) -> Fill {
    times(&[s.width, s.height])
}

pub(super) fn box_size(s: &Size3) -> Fill {
    times(&[s.width, s.height, s.depth])
}

/// Whether two devices have the same depth, which neither has blank.
pub(super) fn is_as_deep(a: &DeviceSize, b: &DeviceSize) -> bool {
    a.depth.zip(b.depth).is_some_and(|(a, b)| super::same(a, b))
}

/// A device's size beside `other`: its depth only where that is what differs.
pub(super) fn size(s: Option<DeviceSize>, other: &DeviceSize) -> Fill {
    match s {
        Some(s) if is_as_deep(&s, other) => front(&s.front()),
        s => whole(s),
    }
}

fn whole(s: Option<DeviceSize>) -> Fill {
    let Some(s) = s else { return Fill::Word("no size") };
    s.whole().map_or_else(|| Fill::Text(format!("{} \u{d7} \u{2014}", front(&s.front()).as_text().unwrap_or_default())), |w| box_size(&w))
}

/// `60 × 60 × 45, and 65 behind the door`: a device that goes through `face`. While its depth behind is blank, its size alone.
pub(super) fn through(size: Option<DeviceSize>, behind: Option<Mm>, face: Face) -> Fill {
    let Some(behind) = behind else { return whole(size) };
    let said =
        if face.is_door() { Sentence::new("{size}, and {behind} behind the door") } else { Sentence::new("{size}, and {behind} behind the wall") };
    said.with("size", whole(size)).with("behind", mm(behind)).into()
}

pub(super) fn shape(s: &CutOutShape) -> Fill {
    match s {
        CutOutShape::Round { diameter } => Fill::Text(format!("\u{d8}{}", number_text(diameter.0, ""))),
        CutOutShape::Rect { width, height } => times(&[*width, *height]),
    }
}

/// `-K01: 45 × 90 → 45 × 98`, and whether 3D worked it out from other numbers.
pub(super) fn values(who: Fill, ours: Fill, theirs: Fill, from: Origin) -> Sentence {
    let said = match from {
        Origin::Measured => Sentence::new("{who}: {ours} \u{2192} {theirs}"),
        Origin::WorkedOut => Sentence::new("{who}: {ours} \u{2192} {theirs}, worked out in 3D"),
    };
    said.with("who", who).with("ours", ours).with("theirs", theirs)
}

pub(super) fn parts(who: &Fill, ours: Option<&PartText>, theirs: &PartText) -> Sentence {
    let ours = ours.map_or(Fill::Word("no manufacturer part number"), |p| p.as_str().into());
    Sentence::new("{who}: part {ours} \u{2192} {theirs}").with("who", who.clone()).with("ours", ours).with("theirs", theirs.as_str())
}

/// Whether two lines say the same of two things.
pub(super) fn same_change(a: &Sentence, b: &Sentence) -> bool {
    let rest = |s: &Sentence| s.values().iter().filter(|(k, _)| *k != "who").cloned().collect::<Vec<_>>();
    a.template() == b.template() && rest(a) == rest(b)
}

/// `line` said of the `n` devices of part `part`: `Maker 45-A, 12 devices: 45 × 90 → 45 × 98`.
pub(super) fn of_part(line: &Sentence, part: &PartLine, n: usize) -> Sentence {
    let name: Vec<&str> = part.manufacturer().into_iter().chain(part.manufacturer_part_no()).collect();
    let who = Sentence::new("{part}, {n} devices").with("part", name.join(" ")).with("n", n);
    let who = Fill::from(who);
    line.values().iter().fold(Sentence::new(line.template()), |s, (k, v)| s.with(k, if *k == "who" { who.clone() } else { v.clone() }))
}

pub(super) fn added(who: &Fill, theirs: impl Into<Fill>) -> Sentence {
    Sentence::new("{who}: added, {theirs}").with("who", who.clone()).with("theirs", theirs)
}

pub(super) fn moved(who: &Fill, ours: Sentence, theirs: Sentence) -> Sentence {
    Sentence::new("{who}: moved from {ours} to {theirs}").with("who", who.clone()).with("ours", ours).with("theirs", theirs)
}

pub(super) fn stays(who: &Fill, ours: Sentence, theirs: Sentence) -> Sentence {
    Sentence::new("{who} stays at {ours}; in 3D {theirs}").with("who", who.clone()).with("ours", ours).with("theirs", theirs)
}

pub(super) fn two_places(who: &Fill, ours: Sentence, theirs: Sentence) -> Sentence {
    Sentence::new("{who}: in ECAD {ours}; in 3D {theirs}").with("who", who.clone()).with("ours", ours).with("theirs", theirs)
}

pub(super) fn off_the_panel(who: &Fill, theirs: Sentence) -> Sentence {
    Sentence::new("{who}: off the panel in ECAD; in 3D {theirs}").with("who", who.clone()).with("theirs", theirs)
}

pub(super) fn pictured(what: Fill) -> Sentence {
    Sentence::new("{what}: new picture").with("what", what)
}

pub(super) fn outlined(what: Fill) -> Sentence {
    Sentence::new("{what}: new outline from the side").with("what", what)
}

pub(super) fn gone(who: &Fill) -> Sentence {
    Sentence::new("{who}: on the panel, and on none of its faces in 3D").with("who", who.clone())
}

pub(super) fn replaced(who: &Fill, by: Mm) -> Sentence {
    Sentence::new("{who}: 3D has one of its own at the same place, {length}; it takes this one's place")
        .with("who", who.clone())
        .with("length", length(by))
}

/// The name a run is left out by: its number where ECAD has it, else what it is and its length.
pub(super) fn run_left_out(who: &Fill, known: bool, r: &DrawnRun) -> String {
    if known && let Fill::Said(n) = who {
        return n.english();
    }
    let what = match r.kind {
        DrawnRunKind::Rail(_) => "rail",
        DrawnRunKind::Trunking(_) => "trunking",
    };
    format!("{what}, {} mm", number_text(r.length.0, ""))
}

/// What became of a thing, for the closing line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Deed {
    Placed,
    Moved,
    Changed,
    TakenOff,
    Stays,
    /// Its picture alone is new.
    Pictured,
    /// Its outline from the side alone is new.
    Outlined,
}

/// What kind of thing it became of.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Kind {
    Device(String),
    Rail,
    Trunking,
    CutOut,
    FittedPlate,
    Enclosure,
}

/// The most devices the closing line names; more are counted.
const NAMED: usize = 5;

/// What the step did, counted by deed and kind.
#[derive(Debug, Clone, Default)]
pub(super) struct Tally(BTreeMap<Deed, Vec<Kind>>);

impl Tally {
    pub(super) fn add(&mut self, deed: Deed, kind: Kind) {
        self.0.entry(deed).or_default().push(kind);
    }

    /// `12 devices moved, 2 rails added`. Devices that came onto the panel, left it or stayed against 3D are named, up to [`NAMED`].
    /// `not_placed` more are in 3D and not on the panel.
    pub(super) fn said(&self, not_placed: usize) -> Option<Sentence> {
        let mut phrases: Vec<Sentence> = self.0.iter().flat_map(|(deed, kinds)| phrases(*deed, kinds)).collect();
        if not_placed > 0 {
            phrases.push(Sentence::new("{n} in 3D not placed").with("n", not_placed));
        }
        (!phrases.is_empty()).then(|| Sentence::subject(Fill::Saids(phrases)))
    }
}

fn phrases(deed: Deed, kinds: &[Kind]) -> Vec<Sentence> {
    let tags: Vec<&str> = kinds.iter().filter_map(|k| if let Kind::Device(t) = k { Some(t.as_str()) } else { None }).collect();
    let count = |kind: &Kind| kinds.iter().filter(|k| *k == kind).count();
    let named = tags.len() == 1 || (tags.len() <= NAMED && !matches!(deed, Deed::Moved | Deed::Changed | Deed::Pictured | Deed::Outlined));
    let mut what: Vec<(bool, Fill)> = Vec::new();
    if !tags.is_empty() {
        let some = if named { Fill::Text(tags.join(", ")) } else { Sentence::new("{n} devices").with("n", tags.len()).into() };
        what.push((true, some));
    }
    let several = |n: usize, one: &'static str, many: Sentence| match n {
        0 => None,
        1 => Some((false, Fill::Word(one))),
        _ => Some((false, many.with("n", n).into())),
    };
    what.extend(several(count(&Kind::Rail), "a rail", Sentence::new("{n} rails")));
    what.extend(several(count(&Kind::Trunking), "a trunking run", Sentence::new("{n} trunking runs")));
    what.extend(several(count(&Kind::CutOut), "a cut-out", Sentence::new("{n} cut-outs")));
    what.extend(several(count(&Kind::FittedPlate), "a fitted plate", Sentence::new("{n} fitted plates")));
    if count(&Kind::Enclosure) > 0 {
        what.push((false, Fill::Word("the enclosure")));
    }
    what.into_iter()
        .map(|(device, what)| {
            let said = match deed {
                Deed::Placed if device => Sentence::new("{what} placed"),
                Deed::Placed => Sentence::new("{what} added"),
                Deed::Moved => Sentence::new("{what} moved"),
                Deed::Changed => Sentence::new("{what} changed"),
                Deed::TakenOff => Sentence::new("{what} taken off the panel"),
                Deed::Stays => Sentence::new("{what} left where ECAD has it"),
                Deed::Pictured => return pictured(what),
                Deed::Outlined => return outlined(what),
            };
            said.with("what", what)
        })
        .collect()
}

/// What a value of a thing that became 3D's counts as.
pub(super) fn deed(what: What) -> Deed {
    match what {
        What::Place => Deed::Moved,
        What::Removal => Deed::TakenOff,
        What::Replacement
        | What::Size
        | What::Part
        | What::Length
        | What::Profile
        | What::Section
        | What::Style
        | What::Shape
        | What::Plate
        | What::Door
        | What::Room => Deed::Changed,
    }
}
