//! The interactive form of Add Reference, the same for a wire and a cable: what it is of, To or From, the link, the place.
//! Like every ECAD form it only collects and resolves values; each commit runs `addreference`.
//!
//! # Semantics
//! - What is clicked says what it is of: a cable's slash, line or reference end is the cable, any other line is a wire, and
//!   a free place is where a wire's arrow goes. A cable's tag or a reference's name can be typed instead.
//! - A cable's link is one of its ends that wait on another page, or none yet. A wire's link is the name it shares.
//! - A From end of a cable that is not drawn on this page yet draws its wires: the place, then their direction and length.
//! - Of several selected wires each is asked for its link in turn. A wire added by hand asks for the next one; Enter ends.

use std::collections::{BTreeSet, VecDeque};

use ecad_canvas::doc::{Entity, EntityKind, Handle};
use ecad_canvas::geom::Vec2;
use ecad_canvas::{Accept, Input, Interactive, Prompt, Says, Session, Step};
use ecad_electrical::commands::input::{OUT_OF_RANGE, Point};
use ecad_electrical::references::cables::{self as rules, ORPHAN_ACI, REFERENCE_ACI};
use ecad_electrical::references::commands::add::{AddReferenceParams, Addreference, ReferenceLink, arrow_place};
use ecad_electrical::references::commands::change;
use ecad_model::connectivity::derive::CableReference;
use ecad_model::objects::aid::ReferenceDirection;
use ecad_model::{CableId, Document, Op, PageId, Pt, RepresentationId, RouteEnd, RouteId, Subject};

use crate::ProjectError;
use crate::cables::interact::view::cable_named;
use crate::pointer::pick::{can_start, in_range, pick, pixel, pt, read, v2};
use crate::pointer::preview::{line_kind, preview_entity, preview_text, ring_kind};
use crate::project::{Mapped, Project};
use crate::properties::forms::{R, Safe, commit_of, not_a_point, other, safely};

/// The ring of a reference in a preview, in screen pixels (`ecad.ref-size`).
const RING: f64 = rules::RING_PX as f64;
/// `ecad.preview-text` height in screen pixels.
const PREVIEW_TEXT_PX: f64 = 12.0;
/// Most ends or names `List` shows.
const MAX_LISTED: usize = 20;
/// Most ends or names offered as buttons; `List` shows the others.
const MAX_OFFERED: usize = 6;
/// Linked to no end yet.
const NONE_YET: &str = "None yet";
const NOTHING_OF: &str = "That has no reference: click a wire, a cable or a free place.";

/// `addreference`: step by step, from what is selected or clicked.
pub(crate) fn addreference(s: &Session) -> R<Box<dyn Interactive>> {
    can_start(s)?;
    let waiting = read(s, |p, _| Ok(latest_waiting(p))).ok().flatten();
    Ok(Box::new(Safe(Add { waiting, ..Add::default() })))
}

/// What the reference is of.
#[derive(Debug, Clone, PartialEq)]
enum What {
    Cable(CableId),
    /// A wire: where its arrow stands, when that is known already, and the potential it carries.
    Wire {
        at: Option<Pt>,
        potential: Option<String>,
    },
}

/// The link chosen.
#[derive(Debug, Clone, PartialEq)]
enum Link {
    /// A cable's other end, or none yet.
    End(Option<RepresentationId>),
    /// The name a wire's reference shares.
    Name(String),
}

#[derive(Default)]
struct Add {
    /// The end added most recently that waits for its other end, its cable and that cable's name.
    waiting: Option<(RepresentationId, CableId, String)>,
    what: Option<What>,
    /// The other selected wires, still to come.
    next: VecDeque<What>,
    direction: Option<ReferenceDirection>,
    link: Option<Link>,
    at: Option<Pt>,
    /// The waiting end taken with Enter at the first step: what the link offers first.
    from: Option<RepresentationId>,
    /// The name of the last reference placed in this run.
    placed: bool,
}

/// The end added most recently that has no other end, with its cable: the latest edit in the history that added one.
fn latest_waiting(p: &Project) -> Option<(RepresentationId, CableId, String)> {
    let doc = p.ledger.document();
    let waiting: Vec<CableReference> = rules::all(doc).into_iter().filter(|r| r.orphan).collect();
    if waiting.is_empty() {
        return None;
    }
    let ids: BTreeSet<RepresentationId> = waiting.iter().map(|r| r.reference).collect();
    let latest = p.ledger.log().iter().rev().find_map(|tx| {
        tx.ops.iter().rev().find_map(|op| match op {
            Op::LinkRepresentation { id, .. } if ids.contains(id) => Some(*id),
            _ => None,
        })
    });
    let r = match latest {
        Some(id) => waiting.iter().find(|r| r.reference == id),
        None => waiting.last(),
    }?;
    Some((r.reference, r.cable, ecad_electrical::cables::cable_title(doc, r.cable)))
}

/// What a mapped object's reference would be of; `near`: where it was clicked.
fn what_of(doc: &Document, page: PageId, m: Mapped, near: Option<Pt>) -> Option<What> {
    let line = match m {
        Mapped::Item(i) => match doc.representation_of_item(i)?.1.subject {
            Subject::Route(r) => Some(r),
            _ => None,
        },
        Mapped::Tee(r) | Mapped::EndName(r) | Mapped::WireOrder(r) => Some(r),
        Mapped::Label(w) => {
            ecad_electrical::wires::routes::routes_of_wire(doc, w).into_iter().find(|r| doc.routes().get(r).is_some_and(|x| x.page == page))
        }
        _ => None,
    };
    if let Some(k) = line.and_then(|r| doc.cables_on_route(r).into_iter().next()) {
        return Some(What::Cable(k));
    }
    if let Ok(k) = cable_named(doc, m) {
        return Some(What::Cable(k));
    }
    line.map(|r| wire(doc, r, near))
}

/// Line `r`'s wire: its arrow stands at its loose end, the one nearest `near` of two.
fn wire(doc: &Document, r: RouteId, near: Option<Pt>) -> What {
    let route = doc.routes().get(&r);
    let loose: Vec<Pt> = route
        .and_then(|x| Some((x, x.end_points()?)))
        .map(|(x, ends)| ends.into_iter().zip(x.ends).filter(|(_, e)| *e == RouteEnd::Free).map(|(p, _)| p).collect())
        .unwrap_or_default();
    let at = match (loose.as_slice(), near) {
        ([one], _) => Some(*one),
        (many, Some(n)) => many.iter().copied().min_by(|a, b| a.dist(n).total_cmp(&b.dist(n))),
        _ => None,
    };
    let conn = doc.connectivity();
    let of_net = || {
        let w = ecad_electrical::wires::routes::wire_of_route(doc, r)?;
        ecad_model::connectivity::wiring::net_potential(doc, conn.net(conn.net_of_conductor(w)?)?).name
    };
    let own = route.and_then(|x| x.potential).map(|p| doc.settings().wiring.potential_name(p));
    What::Wire { at, potential: own.or_else(of_net) }
}

/// The first few, and whether there are more.
fn offered(all: &[String]) -> (Vec<String>, bool) {
    (all.iter().take(MAX_OFFERED).cloned().collect(), all.len() > MAX_OFFERED)
}

impl Add {
    /// The cable's ends this one may be linked to, with their words, the one taken with Enter first.
    fn ends(&self, s: &Session, k: CableId, direction: ReferenceDirection) -> Vec<(String, RepresentationId)> {
        read(s, |p, page| {
            let doc = p.ledger.document();
            let mut found = rules::waiting(doc, page, k, direction, None).map_err(ProjectError::from)?;
            found.sort_by_key(|r| Some(r.reference) != self.from);
            Ok(change::named(doc, &found))
        })
        .unwrap_or_default()
    }

    /// Why a `direction` end of what is chosen can't go on this page.
    fn off(&self, s: &Session, direction: ReferenceDirection) -> Option<String> {
        let Some(What::Cable(k)) = &self.what else { return None };
        read(s, |p, page| rules::check_reference(p.ledger.document(), page, *k, direction).map_err(ProjectError::from)).err().map(|e| e.to_string())
    }

    /// The arriving wires of `k` from `link` are drawn with this end: it goes on from there, and is not drawn here yet.
    fn draws_wires(&self, s: &Session) -> bool {
        let (Some(What::Cable(k)), Some(ReferenceDirection::From), Some(Link::End(Some(from)))) = (&self.what, self.direction, &self.link) else {
            return false;
        };
        read(s, |p, page| Ok(plan(p.ledger.document(), page, *k, *from, Pt::new(0.0, 0.0), Pt::new(1.0, 0.0), 0.0).is_some())).unwrap_or(false)
    }

    fn choose(&mut self, s: &mut Session, what: What) -> R<Step> {
        if let What::Cable(_) = what {
            self.what = Some(what);
            // An end that can go neither way says why at once.
            if let (Some(why), Some(_)) = (self.off(s, ReferenceDirection::From), self.off(s, ReferenceDirection::To)) {
                self.what = None;
                return Err(other(why));
            }
        } else {
            if let What::Wire { at, .. } = &what {
                self.at = *at;
            }
            self.what = Some(what);
        }
        Ok(Step::Continue)
    }

    fn turn(&mut self, s: &mut Session, d: ReferenceDirection) -> R<Step> {
        if let Some(why) = self.off(s, d) {
            return Err(other(why));
        }
        self.direction = Some(d);
        if let Some(What::Cable(k)) = &self.what
            && self.ends(s, *k, d).is_empty()
        {
            self.link = Some(Link::End(None));
        }
        self.ready(s)
    }

    /// Commit when nothing more is asked: the place of a wire's end is known from the wire.
    fn ready(&mut self, s: &mut Session) -> R<Step> {
        match (&self.what, &self.link, self.at) {
            (Some(What::Wire { .. }), Some(Link::Name(_)), Some(at)) => self.finish(s, at, None),
            _ => Ok(Step::Continue),
        }
    }

    fn list(&self, s: &mut Session) {
        let lines = match (&self.what, self.direction) {
            (Some(What::Cable(k)), Some(d)) => self.ends(s, *k, d).into_iter().map(|(w, _)| w).collect(),
            (Some(What::Wire { .. }), _) => read(s, |p, _| {
                Ok(ecad_electrical::continuations::names_shared(p.ledger.document())
                    .into_iter()
                    .map(|(n, ends)| if ends == 1 { format!("{n}: 1 end, waiting for another") } else { format!("{n}: {ends} ends") })
                    .collect::<Vec<_>>())
            })
            .unwrap_or_default(),
            _ => read(s, |p, _| {
                let doc = p.ledger.document();
                let ends = rules::all(doc).into_iter().filter(|r| r.orphan);
                Ok(ends
                    .map(|r| {
                        format!(
                            "{} ({}) on {} ({}): {}",
                            ecad_electrical::cables::cable_title(doc, r.cable),
                            ecad_electrical::continuations::direction_word(r.direction),
                            rules::page_number_words(doc, r.page),
                            r.locator(),
                            ecad_electrical::cables::slash::wires(r.wires_here)
                        )
                    })
                    .chain(
                        ecad_electrical::continuations::names_shared(doc)
                            .into_iter()
                            .filter(|(_, n)| *n == 1)
                            .map(|(n, _)| format!("{n}: 1 end, waiting for another")),
                    )
                    .collect::<Vec<_>>())
            })
            .unwrap_or_default(),
        };
        if lines.is_empty() {
            s.echo("None waiting.");
        }
        let more = lines.len().saturating_sub(MAX_LISTED);
        for l in lines.into_iter().take(MAX_LISTED) {
            s.echo(l);
        }
        if more > 0 {
            s.echo(format!("and {more} more."));
        }
    }

    /// Step 1: a cable's tag or a reference's name, typed.
    fn typed(&mut self, s: &mut Session, t: &str) -> R<Step> {
        let known = read(s, |p, _| {
            let doc = p.ledger.document();
            Ok((ecad_electrical::cables::commands::cables::cable_named(doc, t).map_err(|e| e.to_string()), rules::cables_tagged(doc, t).len()))
        })
        .map_err(other)?;
        match known {
            (Ok(k), _) => self.choose(s, What::Cable(k)),
            // Several cables of that tag, or a tag no cable has: not a name.
            (Err(why), n) if n > 0 || t.trim().starts_with('-') => Err(other(why)),
            (Err(_), _) => {
                let name = ecad_electrical::wires::valid_name(t).map_err(other)?;
                self.link = Some(Link::Name(name));
                self.choose(s, What::Wire { at: None, potential: None })
            }
        }
    }

    /// The name offered for a wire's link: its potential's, else the last one used.
    fn name_default(&self, s: &Session) -> Option<String> {
        let own = match &self.what {
            Some(What::Wire { potential, .. }) => potential.clone().filter(|p| ecad_electrical::wires::valid_name(p).is_ok()),
            _ => None,
        };
        own.or_else(|| read(s, |p, _| Ok(p.defaults.last_continuation.clone())).ok().flatten())
    }

    fn link_step(&mut self, s: &mut Session, i: Input) -> R<Step> {
        let direction = self.direction.unwrap_or(ReferenceDirection::To);
        match (&self.what, i) {
            (_, Input::Keyword(k)) if k == "List" => {
                self.list(s);
                return Ok(Step::Continue);
            }
            (_, Input::Text(t)) if matches!(t.trim().to_ascii_lowercase().as_str(), "l" | "list") => {
                self.list(s);
                return Ok(Step::Continue);
            }
            (_, Input::Keyword(k)) if k == "Undo" => {
                self.direction = None;
                return Ok(Step::Continue);
            }
            (Some(What::Cable(k)), i) => {
                let ends = self.ends(s, *k, direction);
                let end = match i {
                    Input::Enter => ends.first().map(|(_, r)| *r),
                    Input::Text(t) | Input::Keyword(t) if t.eq_ignore_ascii_case(NONE_YET) || t.trim().eq_ignore_ascii_case("none") => None,
                    Input::Text(t) | Input::Keyword(t) => {
                        // The whole words, or the place alone when one end stands there.
                        let t = t.trim();
                        let at_place: Vec<_> = ends.iter().filter(|(w, _)| w.split("  ").next() == Some(t)).collect();
                        let found = ends.iter().find(|(w, _)| w == t).or(match at_place.as_slice() {
                            [one] => Some(*one),
                            _ => None,
                        });
                        Some(found.map(|(_, r)| *r).ok_or_else(|| other("No end of this cable waits there: pick one of those shown, or None yet."))?)
                    }
                    _ => return Ok(Step::Continue),
                };
                self.link = Some(Link::End(end));
            }
            (_, Input::Enter) => match self.name_default(s) {
                Some(n) => self.link = Some(Link::Name(n)),
                None => return Err(other("Type the name it shares with its other end (24V, L1).")),
            },
            (_, Input::Text(t) | Input::Keyword(t)) => self.link = Some(Link::Name(ecad_electrical::wires::valid_name(&t).map_err(other)?)),
            _ => return Ok(Step::Continue),
        }
        self.ready(s)
    }

    fn finish(&mut self, s: &mut Session, at: Pt, toward: Option<Pt>) -> R<Step> {
        let (Some(what), Some(direction), Some(link)) = (self.what.clone(), self.direction, self.link.clone()) else { return Ok(Step::Continue) };
        let (cable, name, link) = match (what, link) {
            (What::Cable(k), Link::End(e)) => (Some(k), None, e.map(ReferenceLink::Reference)),
            (_, Link::Name(n)) => (None, Some(n), None),
            (What::Wire { .. }, Link::End(_)) => return Ok(Step::Continue),
        };
        let params = AddReferenceParams {
            cable,
            name,
            direction,
            at: Point(at),
            link,
            toward: toward.map(Point),
            members: None,
            caption: None,
            rotation: None,
        };
        // The place is asked again when this one is refused.
        self.at = None;
        let r = commit_of::<Addreference>(s, &params)?;
        for l in r.messages {
            s.echo(l);
        }
        if cable.is_some() {
            return Ok(Step::Done);
        }
        // The next selected wire goes the same way and is asked for its own link; else the next one by hand.
        *self = Add { next: std::mem::take(&mut self.next), placed: true, ..Add::default() };
        match self.next.pop_front() {
            Some(w) => {
                self.direction = Some(direction);
                self.choose(s, w)
            }
            None => Ok(Step::Continue),
        }
    }

    fn step(&mut self, s: &mut Session, i: Input) -> R<Step> {
        if let Input::Point(p) = &i
            && !in_range(*p)
        {
            return Err(other(OUT_OF_RANGE));
        }
        if self.what.is_none() {
            return match i {
                Input::Point(p) => {
                    let what = match pick(s, p) {
                        None => Some(What::Wire { at: Some(pt(p)), potential: None }),
                        Some(h) => read(s, |proj, page| {
                            let m = proj.pages.get(&page).and_then(|v| v.map.get(h));
                            Ok(m.and_then(|m| what_of(proj.ledger.document(), page, m, Some(pt(p)))))
                        })
                        .map_err(other)?,
                    };
                    let what = what.ok_or_else(|| other(NOTHING_OF))?;
                    self.choose(s, what)
                }
                Input::Enter => match self.waiting.take() {
                    Some((r, k, _)) => {
                        self.from = Some(r);
                        self.choose(s, What::Cable(k))
                    }
                    None => {
                        if !self.placed {
                            s.echo("No reference is waiting for its other end.");
                        }
                        Ok(Step::Done)
                    }
                },
                Input::Keyword(k) if k == "List" => {
                    self.list(s);
                    Ok(Step::Continue)
                }
                Input::Text(t) | Input::Keyword(t) => self.typed(s, &t),
                _ => Ok(Step::Continue),
            };
        }
        if self.direction.is_none() {
            let word = match i {
                Input::Keyword(k) if k == "Undo" => {
                    (self.what, self.link, self.at) = (None, None, None);
                    return Ok(Step::Continue);
                }
                Input::Keyword(t) | Input::Text(t) => t.trim().to_ascii_lowercase(),
                Input::Enter => return Err(other("Say To (it leaves here) or From (it arrives here).")),
                _ => return Ok(Step::Continue),
            };
            return match word.as_str() {
                "t" | "to" => self.turn(s, ReferenceDirection::To),
                "f" | "from" => self.turn(s, ReferenceDirection::From),
                _ => Err(other("Say To (it leaves here) or From (it arrives here).")),
            };
        }
        if self.link.is_none() {
            return self.link_step(s, i);
        }
        match (self.at, i) {
            (_, Input::Keyword(k)) if k == "Undo" => {
                match self.at.take() {
                    Some(_) => {}
                    None => (self.link, self.direction) = (None, None),
                }
                Ok(Step::Continue)
            }
            (None, Input::Point(p)) if self.draws_wires(s) => {
                self.at = Some(pt(p));
                Ok(Step::Continue)
            }
            (None, Input::Point(p)) => self.finish(s, pt(p), None),
            (Some(at), Input::Point(p)) if pt(p).near(at, read(s, |p, _| Ok(p.tolerance)).unwrap_or(1e-6)) => Ok(Step::Continue),
            (Some(at), Input::Point(p)) => self.finish(s, at, Some(pt(p))),
            (_, Input::Enter) => Ok(Step::Done),
            (_, Input::Text(t)) => Err(not_a_point(&t)),
            _ => Ok(Step::Continue),
        }
    }

    /// The arriving wires a click at `toward` would draw.
    fn arriving(&self, s: &Session, toward: Pt) -> Option<rules::Plan> {
        let (Some(What::Cable(k)), Some(Link::End(Some(from))), Some(at)) = (&self.what, &self.link, self.at) else { return None };
        read(s, |p, page| Ok(plan(p.ledger.document(), page, *k, *from, at, toward, p.tolerance))).ok().flatten()
    }
}

fn plan(doc: &Document, page: PageId, k: CableId, from: RepresentationId, at: Pt, toward: Pt, tol: f64) -> Option<rules::Plan> {
    rules::plan_continue(doc, page, k, Some(from), None, at, toward, tol, &crate::styles::draw::LOOK).ok()
}

/// The ring and text a cable end's preview shows at `at`.
/// `left`: the text goes left of the ring (the wires run to the right), as it will be drawn.
fn ring_and_text(s: &Session, at: Pt, text: &str, orphan: bool, left: bool) -> Vec<Entity> {
    let Some(px) = pixel(s) else { return Vec::new() };
    let aci = if orphan { ORPHAN_ACI } else { REFERENCE_ACI };
    let mut out: Vec<Entity> = [RING - 1.0, RING, RING + 1.0].into_iter().map(|d| preview_entity(s, ring_kind(at, d, px), aci)).collect();
    // The preview text is left-aligned; its width is estimated from its characters.
    let width = text.chars().count() as f64 * PREVIEW_TEXT_PX * 0.8 * px;
    let x = if left { at.x - RING * px - width } else { at.x + RING * px };
    out.push(preview_text(s, Pt::new(x, at.y - 4.0 * px), px, text.to_string(), aci));
    out
}

impl Interactive for Add {
    fn name(&self) -> &'static str {
        "ADDREFERENCE"
    }
    /// What is selected: one cable, or one or more wires.
    fn begin(&mut self, s: &mut Session) -> R<Step> {
        safely(s, "addreference", |s| {
            let sel: Vec<Handle> = s.selection();
            let found = read(s, |p, page| {
                let Some(map) = p.pages.get(&page).map(|v| &v.map) else { return Ok(Vec::new()) };
                let doc = p.ledger.document();
                let mut out: Vec<What> = Vec::new();
                for w in sel.iter().take(crate::commands::MAX_HANDLES).filter_map(|h| what_of(doc, page, map.get(*h)?, None)) {
                    if !out.contains(&w) {
                        out.push(w);
                    }
                }
                Ok(out)
            })
            .unwrap_or_default();
            let cables = found.iter().filter(|w| matches!(w, What::Cable(_))).count();
            if cables > 1 || (cables == 1 && found.len() > 1) {
                s.echo("Select one cable, or wires only.");
                return Ok(Step::Continue);
            }
            self.next = found.into();
            let Some(first) = self.next.pop_front() else { return Ok(Step::Continue) };
            if let Err(e) = self.choose(s, first) {
                s.echo(e.to_string());
            }
            Ok(Step::Continue)
        })
    }
    fn prompt(&self, s: &Session) -> Prompt {
        let Some(what) = &self.what else {
            let p =
                Prompt::new("Click a wire, a cable or a free place, or type a cable or a name", Accept { text: true, ..Accept::POINT }).kw(&["List"]);
            return match &self.waiting {
                Some((_, _, tag)) => p.default(tag.clone()).offer(vec![tag.clone()]),
                None => p,
            };
        };
        let Some(direction) = self.direction else {
            let off = [("To", ReferenceDirection::To), ("From", ReferenceDirection::From)];
            let off = off.into_iter().filter_map(|(w, d)| Some((w.to_string(), self.off(s, d)?)));
            return Prompt::new("Does it leave here (To) or arrive here (From)?", Accept::TEXT).kw(&["To", "From", "Undo"]).off(off.collect());
        };
        match (what, &self.link) {
            (What::Cable(k), None) => {
                let ends: Vec<String> = self.ends(s, *k, direction).into_iter().map(|(w, _)| w).collect();
                let (mut shown, more) = offered(&ends);
                let default = shown.first().cloned().unwrap_or_else(|| NONE_YET.into());
                shown.push(NONE_YET.into());
                let keys: &[&str] = if more { &["List", "Undo"] } else { &["Undo"] };
                Prompt::new("Which end is it linked to?", Accept::TEXT).kw(keys).offer(shown).default(default)
            }
            (What::Wire { .. }, None) => {
                let all: Vec<String> = read(s, |p, _| Ok(ecad_electrical::continuations::names_shared(p.ledger.document())))
                    .unwrap_or_default()
                    .into_iter()
                    .map(|(n, _)| n)
                    .collect();
                let default = self.name_default(s);
                let (mut shown, _) = offered(&all);
                if let Some(d) = &default {
                    shown.retain(|n| n != d);
                    shown.insert(0, d.clone());
                }
                let p =
                    Prompt::new("Which reference does it belong with? Pick one or type a new name", Accept::TEXT).kw(&["List", "Undo"]).offer(shown);
                match default {
                    Some(d) => p.default(d),
                    None => p,
                }
            }
            (_, Some(_)) => match self.at {
                None => Prompt::new("Specify reference point", Accept::POINT).kw(&["Undo"]),
                Some(at) => Prompt::new("Specify direction and length of the wires", Accept::POINT).kw(&["Undo"]).base(v2(at)),
            },
        }
    }
    fn input(&mut self, s: &mut Session, i: Input) -> R<Step> {
        safely(s, "addreference", |s| self.step(s, i))
    }
    /// The arrow at the cursor, or the arriving wires and their slash, as they will be drawn.
    fn preview(&self, s: &Session, cursor: Vec2) -> Vec<EntityKind> {
        let (Some(direction), Some(link)) = (self.direction, &self.link) else { return Vec::new() };
        if !in_range(cursor) {
            return Vec::new();
        }
        if let Link::Name(_) = link {
            return read(s, |p, page| {
                let doc = p.ledger.document();
                let symbol = ecad_electrical::continuations::arrow_symbol(doc, ecad_electrical::continuations::PROJECT_CHOICE)?;
                let place = arrow_place(doc, page, symbol, direction, pt(cursor), None)?;
                let def = ecad_electrical::continuations::arrow_definition(doc, symbol)?;
                Ok(def
                    .graphics
                    .iter()
                    .filter_map(|g| ecad_model::geometry::geom::placed(g, &place))
                    .map(|g| crate::convert::kind_for_primitive(&g))
                    .collect())
            })
            .unwrap_or_default();
        }
        let Some(at) = self.at else { return Vec::new() };
        let Some(plan) = self.arriving(s, pt(cursor)) else { return vec![line_kind(at, pt(cursor))] };
        let mut out: Vec<EntityKind> = plan.stubs.iter().take(500).map(|st| line_kind(st.a, st.b)).collect();
        out.push(line_kind(plan.slash.0, plan.slash.1));
        out
    }
    /// How many wires go on.
    fn says(&self, s: &Session, cursor: Vec2) -> Option<Says> {
        self.at.filter(|_| in_range(cursor))?;
        let plan = self.arriving(s, pt(cursor))?;
        let n = plan.stubs.len();
        let mut text = format!("-> {} continue", if n == 1 { "1 wire".to_string() } else { format!("{n} wires") });
        if !plan.skipped.is_empty() {
            text.push_str(&format!(", {} skipped", plan.skipped.len()));
        }
        Some(Says { text, refused: false })
    }
    /// The ring and the text a cable's end will show: at the cursor, then at its point.
    fn preview_objects(&self, s: &Session, cursor: Vec2) -> Vec<Entity> {
        let Some(Link::End(link)) = &self.link else { return Vec::new() };
        if !in_range(cursor) {
            return Vec::new();
        }
        let Ok((text, orphan)) = read(s, |p, _| Ok(rules::next_text(p.ledger.document(), *link))) else { return Vec::new() };
        match self.at {
            None => ring_and_text(s, pt(cursor), &text, orphan, false),
            Some(at) => ring_and_text(s, at, &text, orphan, cursor.x > at.x),
        }
    }
}
