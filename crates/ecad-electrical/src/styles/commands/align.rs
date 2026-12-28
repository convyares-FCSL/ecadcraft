//! `aligntags`: wire numbers and device tags moved until each is level with one of them.

use std::collections::BTreeMap;

use ecad_model::look::Look;
use ecad_model::{Document, Justify, Op, PageId, Pt, RepresentationId, Route, RouteId, Subject, TextHAlign};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::text_places::{self, Asked, AskedPlace, PlacedText};
use crate::commands::run::{Cx, Generic, Outcome, Reply, Request};
use crate::devices::text_place::drawn_box;
use crate::devices::texts::{PageText, TextOf};
use crate::error::CmdError;
use crate::wires::labels::{Which, WireLabel, label_box};

const NO_TAG: &str = "There is no wire number and no shown device tag there.";
/// Nearer than this, two tags are level.
const LEVEL_MM: f64 = 1e-6;

ecad_model::word_enum! {
    /// Which way a device's tag moves. A wire's number has its wire to say so.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
    pub enum Way {
        /// Beside a wire's number, the way that number's wire runs; beside another tag, the shorter of the two.
        #[default]
        Auto,
        /// Up or down, to the same height.
        Height,
        /// Left or right, until their sides are in one line: the side the first is written from.
        Side,
    }
}

/// A tag on the active page: a wire's number, or a device's tag beside one of its symbols.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[serde(deny_unknown_fields)]
pub struct TagAt {
    /// The drawing it belongs to: the wire's line, or the device's symbol.
    pub representation: RepresentationId,
    /// Which of the places a line shows its number at, when there are several (0 is the number itself).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place: Option<usize>,
    /// Which leg of the line, for a core of a cable drawn as text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub leg: Option<usize>,
}

impl TagAt {
    /// The tag of device symbol `rep`.
    pub fn device(rep: RepresentationId) -> TagAt {
        TagAt { representation: rep, place: None, leg: None }
    }

    /// Wire number `l`; none for where a wire goes, written at its end.
    pub fn number(l: &WireLabel) -> Option<TagAt> {
        let (place, leg) = match l.which {
            Which::Only => (None, None),
            Which::Place(n) => (Some(n), None),
            Which::Leg(n) => (None, Some(n)),
            Which::Stretch(x) => (Some(x.n), None),
            Which::End(_) => return None,
        };
        Some(TagAt { representation: l.rep, place, leg })
    }
}

/// Moves wire numbers and device tags until each is level with `first`, in one step. A wire's number slides along its own
/// wire: up or down on an upright one, left or right on a level one. A device's tag goes straight up or down, or left or
/// right (`way`). Their lower ends, or the side the first is written from, come in one line. One whose wire does not reach, or runs the other
/// way than that of a `first` that is a wire's number, stays and is counted. Each then keeps its place, as one moved by hand.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AligntagsParams {
    /// The tag the others line up with.
    pub first: TagAt,
    /// The tags that move.
    pub others: Vec<TagAt>,
    /// Which way the device tags among them move (default: auto).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub way: Option<Way>,
}

/// What `aligntags` did.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, Copy, PartialEq, Eq)]
pub struct AligntagsReply {
    /// How many are level with the first now.
    pub aligned: usize,
    /// How many stayed, as their wire does not reach so far.
    pub too_short: usize,
    /// How many stayed, as their wire runs the other way.
    pub other_way: usize,
}
impl Reply for AligntagsReply {}

impl AligntagsReply {
    /// What was done, as a person reads it.
    pub fn words(self) -> String {
        let done = if self.aligned == 1 { "1 tag lined up.".to_string() } else { format!("{} tags lined up.", self.aligned) };
        [done, self.stays()].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" ")
    }

    /// Which tags stay where they are, and why; empty when none does.
    pub fn stays(self) -> String {
        let of = |n: usize, one: &str, many: &str| match n {
            0 => None,
            1 => Some(format!("1 stays: {one}.")),
            n => Some(format!("{n} stay: {many}.")),
        };
        let short = of(self.too_short, "its wire does not reach", "their wires do not reach");
        let across = of(self.other_way, "its wire runs the other way", "their wires run the other way");
        short.into_iter().chain(across).collect::<Vec<_>>().join(" ")
    }
}

/// `aligntags`: tags level with one of them.
pub enum Aligntags {}
impl Request for Aligntags {
    const ID: &'static str = "aligntags";
    type Params = AligntagsParams;
    type Reply = AligntagsReply;
}

/// The tags of a page as they are drawn now, read once for all that are aligned.
pub struct Tags {
    numbers: BTreeMap<TagAt, WireLabel>,
    devices: BTreeMap<RepresentationId, Vec<PageText>>,
}

/// Along which line a tag is level: at one height, or at one distance across.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Along {
    Height,
    Side,
}

/// The way wire number `l` slides; none on a wire that runs askew.
fn slides(l: &WireLabel) -> Option<Along> {
    let (up, across) = (l.rotation.sin().abs(), l.rotation.cos().abs());
    if across < LEVEL_MM {
        Some(Along::Height)
    } else if up < LEVEL_MM {
        Some(Along::Side)
    } else {
        None
    }
}

/// What aligning does.
pub struct Plan {
    /// Each tag that ends level with the first, and how far it goes.
    pub moves: Vec<(TagAt, Pt)>,
    pub reply: AligntagsReply,
}

impl Tags {
    pub fn on(doc: &Document, page: PageId, look: &dyn Look) -> Tags {
        let texts = crate::devices::texts::all_texts_measured(doc, page, None, look);
        let labels = crate::wires::labels::labels_clear_of(
            doc,
            &crate::wires::routes::LineWires::new(doc),
            page,
            &std::collections::BTreeSet::new(),
            crate::wires::labels::Drawn { texts: Some(&texts), ..Default::default() },
            look,
            &crate::styles::wire::WireDraws::new(doc),
        );
        let mut devices: BTreeMap<RepresentationId, Vec<PageText>> = BTreeMap::new();
        for t in texts.into_iter().filter(|t| t.shown && matches!(t.text.of, TextOf::Tag | TextOf::Description | TextOf::ManufacturerPartNo)) {
            devices.entry(t.text.rep).or_default().push(t);
        }
        devices.retain(|rep, block| {
            let device = doc.representations().get(rep).is_some_and(|r| matches!(r.subject, Subject::Device(_)));
            device && block.iter().any(|t| t.text.of == TextOf::Tag)
        });
        Tags { numbers: labels.into_iter().filter_map(|l| Some((TagAt::number(&l)?, l))).collect(), devices }
    }

    pub fn is_number(&self, t: &TagAt) -> bool {
        self.numbers.contains_key(t)
    }

    pub fn has(&self, t: &TagAt) -> bool {
        self.is_number(t) || (*t == TagAt::device(t.representation) && self.devices.contains_key(&t.representation))
    }

    /// Every tag of the page.
    pub fn all(&self) -> impl Iterator<Item = TagAt> + '_ {
        self.numbers.keys().copied().chain(self.devices.keys().map(|rep| TagAt::device(*rep)))
    }

    /// The numbers on the line drawn as `rep`.
    pub fn on_line(&self, rep: RepresentationId) -> impl Iterator<Item = TagAt> + '_ {
        self.numbers.keys().copied().filter(move |t| t.representation == rep)
    }

    /// The box of tag `t` on the page.
    pub fn bounds(&self, doc: &Document, t: &TagAt, look: &dyn Look) -> Option<(Pt, Pt)> {
        if let Some(l) = self.numbers.get(t) {
            return Some(label_box(l));
        }
        let tag = self.devices.get(&t.representation)?.iter().find(|x| x.text.of == TextOf::Tag)?;
        Some(drawn_box(doc, &tag.text, look))
    }

    /// The side by which tags line up with `first`: its right end where it is written up to its symbol from the left, its middle
    /// where it is centred, else its left end.
    fn edge(&self, first: &TagAt) -> fn((Pt, Pt)) -> f64 {
        let tag = self.devices.get(&first.representation).and_then(|b| b.iter().find(|x| x.text.of == TextOf::Tag));
        match tag.filter(|t| t.text.rotation.is_upright() && !self.is_number(first)).map(|t| t.text.halign) {
            Some(TextHAlign::Right) => |(_, hi)| hi.x,
            Some(TextHAlign::Center) => |(lo, hi)| (lo.x + hi.x) / 2.0,
            _ => |(lo, _)| lo.x,
        }
    }

    /// How the tags `others` get level with `first`.
    ///
    /// # Errors
    /// One of them is no tag of the page.
    pub fn plan(&self, doc: &Document, first: &TagAt, others: &[TagAt], way: Way, look: &dyn Look) -> Result<Plan, CmdError> {
        let edge = self.edge(first);
        let place = |b: (Pt, Pt)| Pt::new(edge(b), b.0.y);
        let to = place(self.bounds(doc, first, look).ok_or(CmdError::refused(NO_TAG))?);
        let given = self.numbers.get(first).map(slides);
        let mut moves = Vec::new();
        let mut reply = AligntagsReply { aligned: 0, too_short: 0, other_way: 0 };
        for t in others.iter().filter(|t| *t != first).collect::<std::collections::BTreeSet<_>>() {
            let at = place(self.bounds(doc, t, look).ok_or(CmdError::refused(NO_TAG))?);
            let by = |a: Along| match a {
                Along::Height => Pt::new(0.0, to.y - at.y),
                Along::Side => Pt::new(to.x - at.x, 0.0),
            };
            let far = |a: Along| by(a).x.hypot(by(a).y);
            let Some(l) = self.numbers.get(t) else {
                let along = match (way, given.flatten()) {
                    (Way::Height, _) => Along::Height,
                    (Way::Side, _) => Along::Side,
                    (Way::Auto, Some(a)) => a,
                    (Way::Auto, None) if far(Along::Side) < far(Along::Height) => Along::Side,
                    (Way::Auto, None) => Along::Height,
                };
                moves.push((*t, by(along)));
                continue;
            };
            let along = slides(l).filter(|a| given.is_none_or(|g| g == Some(*a)));
            let Some(want) = along.map(by) else {
                reply.other_way += 1;
                continue;
            };
            let got = l.route(doc).and_then(|r| l.slid(r, Pt::new(l.at.x + want.x, l.at.y + want.y))).map(|(_, by)| by);
            match got.filter(|g| g.dist(want) < LEVEL_MM) {
                Some(_) => moves.push((*t, want)),
                None => reply.too_short += 1,
            }
        }
        reply.aligned = moves.len();
        Ok(Plan { moves, reply })
    }

    /// The edit that makes `moves`, and gives `first` the place it has, so that nothing takes the row apart later.
    fn ops(&self, doc: &Document, first: &TagAt, moves: &[(TagAt, Pt)], look: &dyn Look) -> Result<Vec<Op>, CmdError> {
        let mut lines: BTreeMap<RouteId, Route> = BTreeMap::new();
        let mut ops = Vec::new();
        for (t, by) in std::iter::once(&(*first, Pt::new(0.0, 0.0))).chain(moves) {
            let Some(l) = self.numbers.get(t) else {
                ops.extend(self.device_op(doc, t.representation, *by, look)?);
                continue;
            };
            let Some(Subject::Route(r)) = doc.representations().get(&l.rep).map(|x| x.subject) else { continue };
            let Some(was) = doc.routes().get(&r) else { continue };
            let to = l.slid(was, Pt::new(l.at.x + by.x, l.at.y + by.y)).and_then(|(s, _)| was.point_at(s));
            let Some((_, _, to)) = to else { continue };
            let line = lines.entry(r).or_insert_with(|| was.clone());
            let places = text_places::label_places(line, l.which, Some(to))?;
            // One that stands there already is not written again.
            let same = places.len() == line.label_at.len() && places.iter().zip(&line.label_at).all(|(a, b)| (a - b).abs() < LEVEL_MM);
            if !same {
                line.label_at = places;
            }
        }
        for (id, after) in lines {
            let before = doc.routes().get(&id).filter(|r| **r != after);
            ops.extend(before.map(|before| Op::ModifyRoute { id, before: before.clone(), after }));
        }
        Ok(ops)
    }

    /// The op that moves the tag of symbol `rep` by `by`, with what is written under it.
    fn device_op(&self, doc: &Document, rep: RepresentationId, by: Pt, look: &dyn Look) -> Result<Option<Op>, CmdError> {
        let Some(block) = self.devices.get(&rep) else { return Ok(None) };
        let Some(tag) = block.iter().find(|t| t.text.of == TextOf::Tag) else { return Ok(None) };
        let turned = !tag.text.rotation.is_upright();
        // A turned tag is placed by the top left corner of all that is written there.
        let (at, justify) = if turned {
            let boxes = block.iter().map(|t| drawn_box(doc, &t.text, look));
            let corner = boxes.map(|(lo, hi)| Pt::new(lo.x, hi.y)).reduce(|a, b| Pt::new(a.x.min(b.x), a.y.max(b.y)));
            (corner.unwrap_or(tag.text.at), Justify::LeftTop)
        } else {
            (tag.text.at, Justify::of(tag.text.halign, tag.text.valign))
        };
        let t = text_places::target(doc, rep, PlacedText::Tag, None)?;
        let place = AskedPlace::At(Pt::new(at.x + by.x, at.y + by.y), Some(justify));
        let asked = Asked { place: Some(Some(place)), shown: None, rotation: turned.then_some(tag.text.rotation) };
        Ok(text_places::plan(doc, rep, &t, asked, Some(justify))?.op)
    }
}

impl Generic for Aligntags {
    const TITLE: &'static str = "Align Tags";

    fn run(p: AligntagsParams, cx: &mut Cx<'_>) -> Result<Outcome<AligntagsReply>, CmdError> {
        let page = cx.page.ok_or(CmdError::NotFound(ecad_model::Noun::Page))?;
        let tags = Tags::on(cx.doc, page, cx.look);
        let plan = tags.plan(cx.doc, &p.first, &p.others, p.way.unwrap_or_default(), cx.look)?;
        let ops = if plan.moves.is_empty() { Vec::new() } else { tags.ops(cx.doc, &p.first, &plan.moves, cx.look)? };
        Ok(Outcome::edit_if_any("Align tags", ops, plan.reply))
    }
}
