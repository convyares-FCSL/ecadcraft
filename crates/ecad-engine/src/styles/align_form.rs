//! `aligntags` by hand: click the tag to line up with, then click or box the others; they show at their new places, and
//! Enter sets them, in one undo step. With several selected it asks only which one to line up with.

use std::collections::{BTreeMap, BTreeSet};

use ecad_canvas::doc::{Entity, Handle};
use ecad_canvas::geom::{Mat3, Vec2};
use ecad_canvas::{Accept, Input, Interactive, Prompt, Says, Session, Step};
use ecad_electrical::devices::texts::TextOf;
use ecad_electrical::styles::commands::align::{Aligntags, AligntagsParams, Plan, TagAt, Tags, Way};
use ecad_model::{Document, Primitive, Pt, RepresentationId, Subject, Word};

use crate::pointer::pick::{can_start, pick, read};
use crate::pointer::preview::{ATTACHED_ACI, preview_entity};
use crate::project::{HandleMap, Mapped};
use crate::properties::forms::{R, Safe, other, safely};
use crate::styles::draw::LOOK;

const NOTHING_THERE: &str = "No tag there. Click a wire's number or a device's tag.";
const ONE_ALONE: &str = "Nothing was lined up.";
/// The words offered for which way device tags move, in the order of [`Way`].
const WAYS: [&str; 3] = ["Auto", "Height", "Side"];

/// `aligntags`: tags brought level with one of them.
pub(crate) fn align(s: &Session) -> R<Box<dyn Interactive>> {
    can_start(s)?;
    Ok(Box::new(Safe(Align::default())))
}

#[derive(Default)]
struct Align {
    /// The page's tags, and what each is drawn as.
    tags: Option<Tags>,
    parts: BTreeMap<TagAt, Vec<Handle>>,
    first: Option<TagAt>,
    others: BTreeSet<TagAt>,
    /// Whether `others` were selected before the command: it then asks only for the first.
    given: bool,
    way: Way,
}

/// What handle `h` draws a part of: a tag, or a line or symbol whose tags are meant.
enum Hit {
    Tag(TagAt),
    Line(RepresentationId),
}

fn hit(doc: &Document, map: &HandleMap, tags: &Tags, h: Handle) -> Option<Hit> {
    if let Some((rep, number)) = map.label_rep(h) {
        return tags.on_line(rep).find(|t| t.place.or(t.leg) == number).map(Hit::Tag);
    }
    if let Some((rep, of)) = map.tag_text_of(h) {
        let block = matches!(of, TextOf::Tag | TextOf::Description | TextOf::ManufacturerPartNo);
        return Some(Hit::Tag(TagAt::device(rep))).filter(|_| block);
    }
    let Some(Mapped::Item(i)) = map.get(h) else { return None };
    let (rep, r) = doc.representation_of_item(i)?;
    match r.subject {
        Subject::Route(_) => Some(Hit::Line(rep)),
        Subject::Device(_) => Some(Hit::Tag(TagAt::device(rep))),
        _ => None,
    }
}

impl Align {
    /// Reads the page's tags once: nothing changes while the command asks.
    fn read_page(&mut self, s: &Session) -> R<()> {
        if self.tags.is_some() {
            return Ok(());
        }
        let (tags, parts) = read(s, |p, page| {
            let doc = p.ledger.document();
            let tags = Tags::on(doc, page, &LOOK);
            let mut parts: BTreeMap<TagAt, Vec<Handle>> = BTreeMap::new();
            if let Some(map) = p.pages.get(&page).map(|v| &v.map) {
                for h in map.label_handles().chain(map.tag_text_handles()) {
                    if let Some(Hit::Tag(t)) = hit(doc, map, &tags, h) {
                        parts.entry(t).or_default().push(h);
                    }
                }
            }
            Ok((tags, parts))
        })
        .map_err(other)?;
        (self.tags, self.parts) = (Some(tags), parts);
        Ok(())
    }

    /// The tags `handles` stand for: a tag, a device's own, and the numbers of a line; of one line clicked at `near`, the
    /// number nearest there.
    fn found(&self, s: &Session, handles: &[Handle], near: Option<Pt>) -> BTreeSet<TagAt> {
        let Some(tags) = &self.tags else { return BTreeSet::new() };
        let found = read(s, |p, page| {
            let doc = p.ledger.document();
            let Some(map) = p.pages.get(&page).map(|v| &v.map) else { return Ok(BTreeSet::new()) };
            let far = |t: &TagAt| match (near, tags.bounds(doc, t, &LOOK)) {
                (Some(p), Some((lo, hi))) => Pt::new((lo.x + hi.x) / 2.0, (lo.y + hi.y) / 2.0).dist(p),
                _ => 0.0,
            };
            let mut out = BTreeSet::new();
            for h in handles {
                match hit(doc, map, tags, *h) {
                    Some(Hit::Tag(t)) => out.extend(Some(t).filter(|t| tags.has(t))),
                    Some(Hit::Line(rep)) if near.is_some() => out.extend(tags.on_line(rep).min_by(|a, b| far(a).total_cmp(&far(b)))),
                    Some(Hit::Line(rep)) => out.extend(tags.on_line(rep)),
                    None => {}
                }
            }
            // A click between the words of a tag is on it.
            if let Some(p) = near.filter(|_| handles.is_empty()) {
                let on = |(lo, hi): (Pt, Pt)| (lo.x..=hi.x).contains(&p.x) && (lo.y..=hi.y).contains(&p.y);
                out.extend(tags.all().find(|t| tags.bounds(doc, t, &LOOK).is_some_and(on)));
            }
            Ok(out)
        });
        found.unwrap_or_default()
    }

    /// Those of `found` of the sort of the first: a box takes the numbers of wires, or the tags of devices.
    fn same_sort(&self, found: BTreeSet<TagAt>) -> BTreeSet<TagAt> {
        let (Some(first), Some(tags)) = (self.first, &self.tags) else { return found };
        found.into_iter().filter(|t| tags.is_number(t) == tags.is_number(&first)).collect()
    }

    fn take(&mut self, s: &mut Session, handles: &[Handle], near: Option<Pt>) -> R<Step> {
        self.read_page(s)?;
        let clicked = handles.len() < 2;
        let found = self.found(s, handles, near.filter(|_| clicked));
        let Some(first) = self.first else {
            let Some(t) = found.first().filter(|_| clicked) else { return Err(other(NOTHING_THERE)) };
            self.first = Some(*t);
            if self.given {
                let others = std::mem::take(&mut self.others);
                self.others = self.same_sort(others);
                return self.set(s);
            }
            return Ok(Step::Continue);
        };
        let mut found = if clicked { found } else { self.same_sort(found) };
        // The first clicked again, as the wheel does with the one it opened on, changes nothing.
        if found.remove(&first) && found.is_empty() {
            return Ok(Step::Continue);
        }
        if found.is_empty() {
            return Err(other(NOTHING_THERE));
        }
        for t in found {
            // A second click leaves it out again.
            if !self.others.insert(t) && clicked {
                self.others.remove(&t);
            }
        }
        Ok(Step::Continue)
    }

    fn set(&mut self, s: &mut Session) -> R<Step> {
        let Some(first) = self.first.filter(|_| self.others.iter().any(|t| Some(*t) != self.first)) else {
            s.echo(ONE_ALONE);
            return Ok(Step::Done);
        };
        let params = AligntagsParams { first, others: self.others.iter().copied().collect(), way: Some(self.way) };
        let done = crate::commands::call::<Aligntags>(s, params).map_err(|e| other(e.to_string()))?;
        s.set_selection(Vec::new());
        s.echo(done.words());
        Ok(Step::Done)
    }

    fn plan(&self, s: &Session) -> Option<Plan> {
        let (tags, first) = (self.tags.as_ref()?, self.first?);
        let others: Vec<TagAt> = self.others.iter().copied().collect();
        read(s, |p, _| Ok(tags.plan(p.ledger.document(), &first, &others, self.way, &LOOK).ok())).ok().flatten()
    }

    /// Whether a device's tag is among those that move, so that there is a way to choose.
    fn moves_devices(&self) -> bool {
        let Some(tags) = &self.tags else { return false };
        self.first.iter().chain(&self.others).any(|t| !tags.is_number(t))
    }
}

impl Interactive for Align {
    fn name(&self) -> &'static str {
        "ALIGNTAGS"
    }
    fn title(&self) -> Option<&'static str> {
        Some("Align")
    }
    fn begin(&mut self, s: &mut Session) -> R<Step> {
        let selected = s.selection();
        if selected.is_empty() {
            return Ok(Step::Continue);
        }
        self.read_page(s)?;
        let found = self.found(s, &selected, None);
        if found.len() > 1 {
            (self.others, self.given) = (found, true);
        } else {
            self.first = found.first().copied();
            s.set_selection(Vec::new());
        }
        Ok(Step::Continue)
    }
    fn prompt(&self, _s: &Session) -> Prompt {
        let ask = match (self.first, self.given) {
            (None, false) => "Select the tag to line up with",
            (None, true) => "Select which of them to line up with",
            (Some(_), _) if self.others.is_empty() => "Select the tags that line up with it",
            (Some(_), _) => "Select more, or Enter to set them",
        };
        let prompt = Prompt::new(ask, Accept::SELECT);
        if !self.moves_devices() {
            return prompt;
        }
        let at = Way::ALL.iter().position(|w| *w == self.way).and_then(|i| WAYS.get(i));
        prompt.kw(&WAYS).default(*at.unwrap_or(&WAYS[0]))
    }
    fn input(&mut self, s: &mut Session, i: Input) -> R<Step> {
        safely(s, "aligntags", |s| match i {
            Input::Point(p) => {
                let handles: Vec<Handle> = pick(s, p).into_iter().collect();
                self.take(s, &handles, Some(Pt::new(p.x, p.y)))
            }
            Input::Pick(handles) => {
                let near = Pt::new(s.cursor.x, s.cursor.y);
                self.take(s, &handles, Some(near))
            }
            Input::Keyword(k) | Input::Text(k) => {
                self.way = Way::parse(&k).ok_or_else(|| other(format!("Choose {}.", WAYS.join(", "))))?;
                Ok(Step::Continue)
            }
            Input::Enter => self.set(s),
            Input::Cancel => Ok(Step::Done),
            Input::Deferred(_) => Ok(Step::Continue),
        })
    }
    fn leaves(&self, s: &Session) -> Vec<Handle> {
        let moves = self.plan(s).map(|p| p.moves).unwrap_or_default();
        moves.iter().filter_map(|(t, _)| self.parts.get(t)).flatten().copied().collect()
    }
    /// The tags at their new places, and a frame round the one they line up with.
    fn preview_objects(&self, s: &Session, _cursor: Vec2) -> Vec<Entity> {
        let Ok(d) = s.doc() else { return Vec::new() };
        let mut out = Vec::new();
        for (t, by) in self.plan(s).map(|p| p.moves).unwrap_or_default() {
            let by = Mat3::translate(Vec2::new(by.x, by.y));
            out.extend(self.parts.get(&t).into_iter().flatten().filter_map(|h| d.entity(*h)).map(|e| {
                let mut e = Entity::clone(e);
                e.kind.transform(&by);
                e
            }));
        }
        let frame =
            self.first.zip(self.tags.as_ref()).and_then(|(t, tags)| read(s, |p, _| Ok(tags.bounds(p.ledger.document(), &t, &LOOK))).ok().flatten());
        if let Some((lo, hi)) = frame {
            let vertices = vec![lo, Pt::new(hi.x, lo.y), hi, Pt::new(lo.x, hi.y)];
            let shape = Primitive::Polyline { vertices, closed: true, bulges: ecad_model::Bulges::STRAIGHT };
            out.push(preview_entity(s, crate::convert::kind_for_primitive(&shape), ATTACHED_ACI));
        }
        out
    }
    fn says(&self, s: &Session, _cursor: Vec2) -> Option<Says> {
        let stays = self.plan(s)?.reply.stays();
        (!stays.is_empty()).then_some(Says { text: stays, refused: false })
    }
}
