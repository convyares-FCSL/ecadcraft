//! The interactive form of Add Reference, the same for a wire and a cable. Two ends are joined: one is clicked, then the
//! other, on any page. Or one end is made alone, by one click.
//! Like every ECAD form it only collects and resolves values; each commit runs `addreference`, or `setprop` where both ends
//! are drawn already.
//!
//! # Semantics
//! - What is clicked says what it is of: a cable's slash, line or reference end is the cable, any other line is a wire, and
//!   a free place is where a wire's arrow goes. A cable's tag or a reference's name can be typed instead.
//! - Two ends: nothing is made until the other end is known, so both are one step to undo. The other end is clicked, or it
//!   is one that waits, found by what it carries, its description, its place or its page
//!   ([`ecad_electrical::references::waiting`]). The first leaves its page (To) and the other arrives (From), unless one of
//!   them waits and says so itself. The first end is kept with the session's choice ([`crate::references::next`]).
//! - Two wires of different potentials are joined after the person was told and said yes.
//! - One end alone goes the way the choice says, or the only way it can, and waits: it is not asked again. An arrow goes on the
//!   loose end of the wire clicked, a cable's end past the loose ends of its wires on the side clicked. Its place is asked only
//!   where nothing ends loose. A wire's may be joined by the name typed at the start.
//! - What was selected is taken at Enter, so that the choice can be changed first; joining two ends, it is the first end at once.
//! - A cable typed by its tag may go on from one of its ends that wait, which are offered. A name typed while two ends are joined
//!   is one end's too, and the way it goes is asked.
//! - A From end of a cable that is not drawn on this page yet draws its wires: the place, then their direction and length.
//! - Of several selected wires each is asked for its link in turn. A wire added by hand asks for the next one; Enter ends.

use std::collections::{BTreeSet, VecDeque};

use ecad_canvas::doc::{Entity, EntityKind, Handle};
use ecad_canvas::geom::Vec2;
use ecad_canvas::{Accept, Input, Interactive, Prompt, Says, Session, Step};
use ecad_electrical::commands::input::{OUT_OF_RANGE, Point};
use ecad_electrical::references::cables::{self as rules, ORPHAN_ACI, REFERENCE_ACI};
use ecad_electrical::references::commands::add::OtherEnd;
use ecad_electrical::references::commands::add::{AddReferenceParams, Addreference, ReferenceLink, arrow_place};
use ecad_electrical::references::commands::change;
use ecad_electrical::references::waiting::{self, EndOf, Waiting};
use ecad_model::connectivity::derive::CableReference;
use ecad_model::objects::aid::ReferenceDirection;
use ecad_model::{CableId, Document, Op, PageId, Pt, RepresentationId, RouteEnd, RouteId, Subject};

use crate::ProjectError;
use crate::cables::interact::view::cable_named;
use crate::pointer::pick::{can_start, in_range, pick, pixel, pt, read, v2};
use crate::pointer::preview::{line_kind, preview_entity, preview_text, ring_kind};
use crate::project::{Mapped, Project};
use crate::properties::forms::{R, Safe, commit_of, not_a_point, other, safely};
use crate::references::next::{Choice, First, FirstEnd};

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
/// What the two ways are called where a person reads them.
const ENDS: &[(&str, &str)] = &[("OneEnd", "One end"), ("TwoEnds", "Join two ends")];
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
    /// An end that waits, drawn already.
    Waits(RepresentationId),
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
    /// A wire's: joined later.
    Later,
}

/// The other end chosen.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Second {
    New(Pt),
    Waits(RepresentationId),
}

/// The session's choice.
fn choice(s: &Session) -> Choice {
    read(s, |p, _| Ok(p.defaults.reference.clone())).unwrap_or_default()
}

fn choose_next<T>(s: &mut Session, f: impl FnOnce(&mut Choice) -> T) -> R<T> {
    crate::commands::on_any_page(s, |p, _| Ok(f(&mut p.defaults.reference)))
}

/// The symbol chosen for a wire's arrow, as `addreference` takes it; a cable's end has none.
fn symbol(s: &Session, cable: Option<CableId>) -> Option<String> {
    if cable.is_some() {
        return None;
    }
    read(s, |p, _| Ok(p.defaults.reference.symbol_in(p.ledger.document()))).ok()
}

/// The arrow or cable end that waits and was clicked.
fn waits_at(doc: &Document, m: Mapped) -> Option<RepresentationId> {
    let Mapped::Item(i) = m else { return None };
    let (rep, r) = doc.representation_of_item(i)?;
    match r.subject {
        Subject::Aid(a) => ecad_electrical::continuations::waits(doc, a).then_some(rep),
        Subject::Cable(_) => rules::reference_of(doc, rep).filter(|r| r.orphan).map(|_| rep),
        _ => None,
    }
}

#[derive(Default)]
struct Add {
    /// The cable's end added most recently that waits for its other end, and that cable's name.
    waiting: Option<(RepresentationId, String)>,
    what: Option<What>,
    /// The other selected wires, still to come.
    next: VecDeque<What>,
    direction: Option<ReferenceDirection>,
    link: Option<Link>,
    at: Option<Pt>,
    /// The first of two ends, while the other is chosen.
    first: Option<First>,
    /// The other end chosen, and what the person is told before the two are joined.
    ask: Option<(Second, String)>,
    /// The name of the last reference placed in this run.
    placed: bool,
}

/// The end added most recently that has no other end, with its cable: the latest edit in the history that added one.
fn latest_waiting(p: &Project) -> Option<(RepresentationId, String)> {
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
    Some((r.reference, ecad_electrical::cables::cable_title(doc, r.cable)))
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

/// What a click at `p` takes: a waiting end, a wire or a cable, else the free place itself.
fn under(s: &Session, p: Vec2) -> Option<What> {
    let Some(h) = pick(s, p) else { return Some(What::Wire { at: Some(pt(p)), potential: None }) };
    read(s, |proj, page| {
        let m = proj.pages.get(&page).and_then(|v| v.map.get(h));
        let doc = proj.ledger.document();
        Ok(m.and_then(|m| waits_at(doc, m).map(What::Waits).or_else(|| what_of(doc, page, m, Some(pt(p))))))
    })
    .ok()
    .flatten()
}

/// The first few, and whether there are more.
fn offered(all: &[String]) -> (Vec<String>, bool) {
    (all.iter().take(MAX_OFFERED).cloned().collect(), all.len() > MAX_OFFERED)
}

impl Add {
    /// The cable's ends this one may be linked to, with their words.
    fn ends(&self, s: &Session, k: CableId, direction: ReferenceDirection) -> Vec<(String, RepresentationId)> {
        read(s, |p, page| {
            let doc = p.ledger.document();
            let found = rules::waiting(doc, page, k, direction, None).map_err(ProjectError::from)?;
            Ok(change::named(doc, &found))
        })
        .unwrap_or_default()
    }

    /// Why a `direction` end of what is chosen can't go on this page.
    fn off(&self, s: &Session, direction: ReferenceDirection) -> Option<String> {
        let Some(What::Cable(k)) = &self.what else { return None };
        read(s, |p, page| rules::check_reference(p.ledger.document(), page, *k, direction).map_err(ProjectError::from)).err().map(|e| e.to_string())
    }

    /// The way offered first: the one chosen in the session, or the only one possible.
    fn way(&self, s: &Session) -> ReferenceDirection {
        let first = choice(s).direction;
        if self.off(s, first).is_some() { first.other() } else { first }
    }

    /// The arriving wires of `k` from `link` are drawn with this end: it goes on from there, and is not drawn here yet.
    fn draws_wires(&self, s: &Session) -> bool {
        let (Some(What::Cable(k)), Some(ReferenceDirection::From), Some(Link::End(Some(from)))) = (&self.what, self.direction, &self.link) else {
            return false;
        };
        read(s, |p, page| Ok(plan(p.ledger.document(), page, *k, *from, Pt::new(0.0, 0.0), Pt::new(1.0, 0.0), 0.0).is_some())).unwrap_or(false)
    }

    /// The reference is of `what`, clicked at `near`.
    fn choose(&mut self, s: &mut Session, what: What, near: Option<Pt>) -> R<Step> {
        if let What::Waits(r) = what {
            return self.go_on_from(s, r);
        }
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
        if !choice(s).one {
            return match self.at {
                Some(at) if self.two(s) => self.start_at(s, at),
                _ => Ok(Step::Continue),
            };
        }
        self.direction = Some(self.way(s));
        match &self.what {
            Some(What::Cable(k)) => {
                let k = *k;
                // One typed or selected may go on from an end that waits; one clicked waits itself.
                if near.is_none() && !self.ends(s, k, self.way(s)).is_empty() {
                    return Ok(Step::Continue);
                }
                self.link = Some(Link::End(None));
                match read(s, |p, page| Ok(rules::past_loose_ends(p.ledger.document(), page, k, near))).ok().flatten() {
                    Some(at) => self.finish(s, at, None),
                    None => Ok(Step::Continue),
                }
            }
            _ => {
                self.link.get_or_insert(Link::Later);
                self.ready(s)
            }
        }
    }

    /// Two ends are joined: nobody typed a name or took a cable's end that waits, and the choice is not one end.
    fn two(&self, s: &Session) -> bool {
        self.link.is_none() && self.direction.is_none() && !choice(s).one
    }

    /// The first of two ends is new, at `at` on this page.
    fn start_at(&mut self, s: &mut Session, at: Pt) -> R<Step> {
        let cable = match &self.what {
            Some(What::Cable(k)) => Some(*k),
            _ => None,
        };
        // A cable leaves only a page it has a wire on: elsewhere it arrives.
        let leaves = self.off(s, ReferenceDirection::To).is_none();
        let description = choice(s).description;
        let first = read(s, |p, page| {
            let doc = p.ledger.document();
            Ok(First {
                page,
                end: FirstEnd::New(at),
                cable,
                direction: if leaves { ReferenceDirection::To } else { ReferenceDirection::From },
                potential: waiting::potential_at(doc, page, at).filter(|_| cable.is_none()),
                carries: match cable {
                    Some(k) => Some(ecad_electrical::cables::cable_title(doc, k)),
                    None => waiting::carried_at(doc, page, at),
                },
                description,
                place: ecad_electrical::references::devices::places::Places::new(doc).text(page, Some(at)),
            })
        })
        .map_err(other)?;
        self.keep(s, Some(first))
    }

    /// The first of two ends is one that waits. A cable's is gone on from here: its place and its wires are asked.
    fn go_on_from(&mut self, s: &mut Session, r: RepresentationId) -> R<Step> {
        let (found, potential) = read(s, |p, _| {
            let doc = p.ledger.document();
            Ok((waiting::all(doc).into_iter().find(|w| w.reference == r), waiting::potential_of(doc, r)))
        })
        .map_err(other)?;
        let w = found.ok_or_else(|| other("That reference has its other end already."))?;
        let direction = w.direction.unwrap_or(ReferenceDirection::To);
        if let EndOf::Cable(k) = w.of {
            if let Some(why) =
                read(s, |p, page| rules::check_reference(p.ledger.document(), page, k, direction.other()).map_err(ProjectError::from)).err()
            {
                return Err(other(why.to_string()));
            }
            (self.what, self.direction, self.link) = (Some(What::Cable(k)), Some(direction.other()), Some(Link::End(Some(r))));
            return Ok(Step::Continue);
        }
        let first = First {
            page: w.page,
            end: FirstEnd::Waits(r),
            cable: None,
            direction,
            potential,
            carries: w.carries.or(Some(w.name)).filter(|n| !n.is_empty()),
            description: w.description,
            place: w.place,
        };
        self.keep(s, Some(first))
    }

    /// Holds the first end, here and where the window reads it. What was typed as its description was taken with it.
    fn keep(&mut self, s: &mut Session, first: Option<First>) -> R<Step> {
        (self.what, self.at, self.ask) = (None, None, None);
        self.first = first.clone();
        choose_next(s, |c| {
            // Given up, its description is typed text again.
            c.description = match (&first, c.first.take()) {
                (None, Some(First { end: FirstEnd::New(_), description, .. })) if c.description.is_empty() => description,
                (None, _) => std::mem::take(&mut c.description),
                (Some(First { end: FirstEnd::New(_), .. }), _) => String::new(),
                (Some(_), _) => std::mem::take(&mut c.description),
            };
            c.first = first;
        })?;
        Ok(Step::Continue)
    }

    /// The ends that wait and can be the other end of `first`.
    fn others(&self, s: &Session, first: &First) -> Vec<Waiting> {
        read(s, |p, _| Ok(first.others(p.ledger.document()))).unwrap_or_default()
    }

    /// The other end of the first one, clicked, picked or typed.
    fn second_step(&mut self, s: &mut Session, first: &First, i: Input) -> R<Step> {
        if let Some((second, _)) = self.ask {
            let joins = match i {
                Input::Enter => Some(true),
                Input::Text(t) | Input::Keyword(t) => ecad_model::naming::words::flag(&t),
                _ => return Ok(Step::Continue),
            };
            return match joins {
                Some(true) => self.join(s, first, second),
                Some(false) => {
                    self.ask = None;
                    Ok(Step::Continue)
                }
                None => Err(other("Say Yes to join them, or No to choose another end.")),
            };
        }
        let second = match i {
            Input::Keyword(k) if k == "Undo" => return self.keep(s, None),
            Input::Keyword(k) if k == "OneEnd" => return self.alone(s, first),
            Input::Keyword(k) if k == "List" => {
                let lines: Vec<String> = self.others(s, first).iter().map(Waiting::words).collect();
                say_list(s, lines);
                return Ok(Step::Continue);
            }
            Input::Text(t) | Input::Keyword(t) => {
                Second::Waits(waiting::named(&self.others(s, first), &t).map_err(|e| other(e.to_string()))?.reference)
            }
            Input::Point(p) => self.clicked(s, first, pt(p))?,
            Input::Enter => return Err(other("Click the other end, pick one that waits, or say OneEnd to leave it for later.")),
            _ => return Ok(Step::Continue),
        };
        let potential = read(s, |p, page| {
            let doc = p.ledger.document();
            Ok(match second {
                Second::New(at) => waiting::potential_at(doc, page, at),
                Second::Waits(r) => waiting::potential_of(doc, r),
            })
        })
        .map_err(other)?;
        match waiting::differ(first.potential.as_deref(), potential.as_deref()).filter(|_| first.cable.is_none()) {
            Some(words) => {
                self.ask = Some((second, words));
                Ok(Step::Continue)
            }
            None => self.join(s, first, second),
        }
    }

    /// What a click at `at` makes the other end of `first`.
    fn clicked(&self, s: &Session, first: &First, at: Pt) -> R<Second> {
        let Some(h) = pick(s, v2(at)) else { return Ok(Second::New(at)) };
        let (waits, what) = read(s, |proj, page| {
            let doc = proj.ledger.document();
            let m = proj.pages.get(&page).and_then(|v| v.map.get(h));
            Ok((m.and_then(|m| waits_at(doc, m)), m.and_then(|m| what_of(doc, page, m, Some(at)))))
        })
        .map_err(other)?;
        if let Some(r) = waits {
            if self.others(s, first).iter().any(|w| w.reference == r) {
                return Ok(Second::Waits(r));
            }
            return Err(other(if first.end == FirstEnd::Waits(r) {
                "That is the first end: click the other one."
            } else {
                "That end cannot be joined with the first: a wire goes on to a wire, and a cable to the same cable."
            }));
        }
        match (first.cable, what) {
            (Some(k), Some(What::Cable(c))) if c != k => Err(other("That is another cable: click where the first one goes on.")),
            (Some(_), _) => Ok(Second::New(at)),
            (None, Some(What::Wire { at: Some(end), .. })) => Ok(Second::New(end)),
            (None, Some(What::Wire { at: None, .. })) => {
                Err(other("Both ends of that line are joined already: click a line with a loose end, or a free place."))
            }
            (None, Some(What::Cable(_))) => Err(other("That is a cable, and the first end is a wire's: click a wire or a free place.")),
            (None, _) => Err(other(NOTHING_OF)),
        }
    }

    /// Joins `first` and the other end, in one step.
    fn join(&mut self, s: &mut Session, first: &First, second: Second) -> R<Step> {
        // Asked again when this one is refused.
        self.ask = None;
        let typed = text_of(choice(s).description);
        let made = |at: Pt, page: Option<PageId>, direction, description| AddReferenceParams {
            page,
            description,
            symbol: symbol(s, first.cable),
            ..AddReferenceParams::new(first.cable, direction, at)
        };
        let lines = match (first.end, second) {
            (FirstEnd::New(at), Second::New(to)) => {
                let here = read(s, |_, page| Ok(page)).map_err(other)?;
                let other = Some(OtherEnd { page: Some(here), at: Point(to), description: typed });
                let params = AddReferenceParams { other, ..made(at, Some(first.page), first.direction, text_of(first.description.clone())) };
                commit_of::<Addreference>(s, &params)?.messages
            }
            (FirstEnd::New(at), Second::Waits(r)) => {
                let leads = self.others(s, first).into_iter().find(|w| w.reference == r).and_then(|w| w.direction);
                let direction = leads.map_or(first.direction, ReferenceDirection::other);
                // Only the first end is made: what was typed since is for it too, if it has none.
                let description = text_of(first.description.clone()).or(typed);
                let params = AddReferenceParams { link: Some(ReferenceLink::Reference(r)), ..made(at, Some(first.page), direction, description) };
                commit_of::<Addreference>(s, &params)?.messages
            }
            (FirstEnd::Waits(r), Second::New(at)) => {
                let params = AddReferenceParams { link: Some(ReferenceLink::Reference(r)), ..made(at, None, first.direction.other(), typed) };
                commit_of::<Addreference>(s, &params)?.messages
            }
            (FirstEnd::Waits(r), Second::Waits(to)) => {
                use ecad_electrical::properties::commands::{Setprop, SetpropParams};
                let arrow = read(s, |p, _| Ok(ecad_electrical::continuations::arrow(p.ledger.document(), r).map(|a| a.aid))).map_err(other)?;
                let arrow = arrow.ok_or_else(|| other(NOTHING_OF))?;
                let params = SetpropParams {
                    aids: Some(ecad_electrical::commands::input::Bounded(vec![arrow])),
                    key: change::LINK_KEY.into(),
                    value: Some(Some(to.hex())),
                    ..SetpropParams::default()
                };
                commit_of::<Setprop>(s, &params)?;
                vec!["The two references are joined.".into()]
            }
        };
        for l in lines {
            s.echo(l);
        }
        choose_next(s, |c| (c.first, c.description) = (None, String::new()))?;
        self.next_one(s)
    }

    /// The first end made alone after all: it waits.
    fn alone(&mut self, s: &mut Session, first: &First) -> R<Step> {
        let FirstEnd::New(at) = first.end else { return self.keep(s, None) };
        let params = AddReferenceParams {
            page: Some(first.page),
            description: text_of(first.description.clone()),
            symbol: symbol(s, first.cable),
            ..AddReferenceParams::new(first.cable, first.direction, at)
        };
        for l in commit_of::<Addreference>(s, &params)?.messages {
            s.echo(l);
        }
        choose_next(s, |c| c.first = None)?;
        self.next_one(s)
    }

    /// Something else is chosen than what was selected.
    fn leave_selected(&mut self, s: &mut Session) -> R<()> {
        self.next.clear();
        choose_next(s, |c| c.selected = false)
    }

    /// After a reference: the next selected wire, asked the same way, else the next one by hand.
    fn next_one(&mut self, s: &mut Session) -> R<Step> {
        *self = Add { next: std::mem::take(&mut self.next), placed: true, ..Add::default() };
        match self.next.pop_front() {
            Some(w) => self.choose(s, w, None),
            None => Ok(Step::Continue),
        }
    }

    /// Commit when nothing more is asked: the place of a wire's end is known from the wire.
    fn ready(&mut self, s: &mut Session) -> R<Step> {
        match (&self.what, &self.link, self.at) {
            (Some(What::Wire { .. }), Some(Link::Name(_) | Link::Later), Some(at)) => self.finish(s, at, None),
            _ => Ok(Step::Continue),
        }
    }

    /// Says the ends that wait: a cable's while one of its is asked for, else every one.
    fn list(&self, s: &mut Session) {
        let lines = match (&self.what, self.direction) {
            (Some(What::Cable(k)), Some(d)) => self.ends(s, *k, d).into_iter().map(|(w, _)| w).collect(),
            _ => read(s, |p, _| Ok(waiting::all(p.ledger.document()).iter().map(Waiting::words).collect())).unwrap_or_default(),
        };
        say_list(s, lines);
    }

    /// Step 1: a cable's tag or a reference's name, typed.
    fn typed(&mut self, s: &mut Session, t: &str) -> R<Step> {
        if let Some(r) =
            RepresentationId::parse(t.trim()).filter(|r| read(s, |p, _| Ok(p.ledger.document().representations().contains_key(r))) == Ok(true))
        {
            return self.go_on_from(s, r);
        }
        let known = read(s, |p, _| {
            let doc = p.ledger.document();
            Ok((ecad_electrical::cables::commands::cables::cable_named(doc, t).map_err(|e| e.to_string()), rules::cables_tagged(doc, t).len()))
        })
        .map_err(other)?;
        match known {
            (Ok(k), _) => self.choose(s, What::Cable(k), None),
            // Several cables of that tag, or a tag no cable has: not a name.
            (Err(why), n) if n > 0 || t.trim().starts_with('-') => Err(other(why)),
            (Err(_), _) => {
                let name = ecad_electrical::wires::valid_name(t).map_err(other)?;
                self.link = Some(Link::Name(name));
                self.choose(s, What::Wire { at: None, potential: None }, None)
            }
        }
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
                (self.what, self.direction) = (None, None);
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
            _ => return Ok(Step::Continue),
        }
        self.ready(s)
    }

    fn finish(&mut self, s: &mut Session, at: Pt, toward: Option<Pt>) -> R<Step> {
        let (Some(what), Some(direction), Some(link)) = (self.what.clone(), self.direction, self.link.clone()) else { return Ok(Step::Continue) };
        let (cable, name, link) = match (what, link) {
            (What::Cable(k), Link::End(e)) => (Some(k), None, e.map(ReferenceLink::Reference)),
            (_, Link::Name(n)) => (None, Some(n), None),
            (What::Wire { .. }, Link::Later) => (None, None, None),
            _ => return Ok(Step::Continue),
        };
        let description = text_of(choice(s).description);
        let (toward, symbol) = (toward.map(Point), symbol(s, cable));
        let params = AddReferenceParams { name, link, toward, description, symbol, ..AddReferenceParams::new(cable, direction, at) };
        // The place is asked again when this one is refused.
        self.at = None;
        let r = commit_of::<Addreference>(s, &params)?;
        for l in r.messages {
            s.echo(l);
        }
        choose_next(s, |c| c.description.clear())?;
        if cable.is_some() {
            return Ok(Step::Done);
        }
        self.next_one(s)
    }

    fn step(&mut self, s: &mut Session, i: Input) -> R<Step> {
        if let Input::Point(p) = &i
            && !in_range(*p)
        {
            return Err(other(OUT_OF_RANGE));
        }
        if let Some(first) = self.first.clone() {
            return self.second_step(s, &first, i);
        }
        if self.what.is_none() {
            return match i {
                Input::Keyword(k) if k == "OneEnd" || k == "TwoEnds" => {
                    choose_next(s, |c| c.one = k == "OneEnd")?;
                    Ok(Step::Continue)
                }
                Input::Keyword(k) if k == "To" || k == "From" => {
                    choose_next(s, |c| c.direction = if k == "To" { ReferenceDirection::To } else { ReferenceDirection::From })?;
                    Ok(Step::Continue)
                }
                // What was selected, now that the choice is as it should be.
                Input::Enter if !self.next.is_empty() => {
                    choose_next(s, |c| c.selected = false)?;
                    self.next_one(s)
                }
                Input::Point(p) => {
                    self.leave_selected(s)?;
                    let what = under(s, p).ok_or_else(|| other(NOTHING_OF))?;
                    self.choose(s, what, Some(pt(p)))
                }
                Input::Enter => match self.waiting.take() {
                    Some((r, _)) => self.go_on_from(s, r),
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
                Input::Text(t) | Input::Keyword(t) => {
                    self.leave_selected(s)?;
                    self.typed(s, &t)
                }
                _ => Ok(Step::Continue),
            };
        }
        if self.two(s) {
            return match i {
                Input::Keyword(k) if k == "Undo" => {
                    self.what = None;
                    Ok(Step::Continue)
                }
                Input::Point(p) => self.start_at(s, pt(p)),
                Input::Text(t) => Err(not_a_point(&t)),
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
                Input::Enter => ecad_electrical::continuations::direction_word(self.way(s)).to_ascii_lowercase(),
                _ => return Ok(Step::Continue),
            };
            self.direction = Some(match word.as_str() {
                "t" | "to" => ReferenceDirection::To,
                "f" | "from" => ReferenceDirection::From,
                _ => return Err(other("Say To (it leaves here) or From (it arrives here).")),
            });
            return self.ready(s);
        }
        if self.link.is_none() {
            return self.link_step(s, i);
        }
        match (self.at, i) {
            (_, Input::Keyword(k)) if k == "Undo" => {
                match self.at.take() {
                    Some(_) => {}
                    // One end alone was asked nothing else.
                    None if choice(s).one => (self.what, self.link, self.direction) = (None, None, None),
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

/// Text typed, if any.
fn text_of(t: String) -> Option<String> {
    Some(t).filter(|t| !t.trim().is_empty())
}

fn say_list(s: &mut Session, lines: Vec<String>) {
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

/// The arrow a wire's `direction` end shows at `at`, as it will be drawn.
fn arrow_at(s: &Session, direction: ReferenceDirection, at: Pt) -> Vec<EntityKind> {
    read(s, |p, page| {
        let doc = p.ledger.document();
        let symbol = ecad_electrical::continuations::arrow_symbol(doc, &p.defaults.reference.symbol_in(doc))?;
        let place = arrow_place(doc, page, symbol, direction, at, None)?;
        let def = ecad_electrical::continuations::arrow_definition(doc, symbol)?;
        let shapes = def.graphics.iter().filter_map(|g| ecad_model::geometry::geom::placed(g, &place));
        Ok(shapes.map(|g| crate::convert::kind_for_primitive(&g)).collect())
    })
    .unwrap_or_default()
}

impl Interactive for Add {
    fn name(&self) -> &'static str {
        "ADDREFERENCE"
    }
    /// What is selected: one cable, or one or more wires.
    fn begin(&mut self, s: &mut Session) -> R<Step> {
        self.first = choose_next(s, Choice::begin)?;
        if self.first.is_some() {
            return Ok(Step::Continue);
        }
        safely(s, "addreference", |s| {
            let sel: Vec<Handle> = s.selection();
            let found = read(s, |p, page| {
                let Some(map) = p.pages.get(&page).map(|v| &v.map) else { return Ok(Vec::new()) };
                let doc = p.ledger.document();
                let mut out: Vec<What> = Vec::new();
                for w in sel.iter().take(crate::commands::MAX_HANDLES).filter_map(|h| {
                    let m = map.get(*h)?;
                    waits_at(doc, m).map(What::Waits).or_else(|| what_of(doc, page, m, None))
                }) {
                    if !out.contains(&w) {
                        out.push(w);
                    }
                }
                Ok(out)
            })
            .unwrap_or_default();
            let cables = found.iter().filter(|w| !matches!(w, What::Wire { .. })).count();
            if cables > 1 || (cables == 1 && found.len() > 1) {
                s.echo("Select one cable or one waiting reference, or wires only.");
                return Ok(Step::Continue);
            }
            self.next = found.into();
            if choice(s).one && matches!(self.next.front(), Some(What::Wire { .. } | What::Cable(_))) {
                choose_next(s, |c| c.selected = true)?;
                return Ok(Step::Continue);
            }
            let Some(first) = self.next.pop_front() else { return Ok(Step::Continue) };
            if let Err(e) = self.choose(s, first, None) {
                s.echo(e.to_string());
            }
            Ok(Step::Continue)
        })
    }
    fn cancelled(&mut self, s: &mut Session) {
        let _ = choose_next(s, Choice::give_up);
    }
    fn takes_back(&self, _s: &Session) -> bool {
        self.first.is_some()
    }
    /// Back to the first end.
    fn back(&mut self, s: &mut Session) {
        if self.ask.take().is_none() {
            let _ = self.keep(s, None);
        }
    }
    fn prompt(&self, s: &Session) -> Prompt {
        if let Some((_, words)) = &self.ask {
            return Prompt::new(format!("{words} Join them?"), Accept::TEXT).kw(&["Yes", "No"]).default("Yes".to_string());
        }
        if let Some(first) = &self.first {
            let words: Vec<String> = self.others(s, first).iter().map(Waiting::words).collect();
            let (shown, _) = offered(&words);
            let accept = Accept { text: true, ..Accept::POINT };
            return Prompt::new("Click the other end, on any page, or pick one that waits", accept)
                .kw(&["OneEnd", "List", "Undo"])
                .named(ENDS)
                .offer(shown);
        }
        let Some(what) = &self.what else {
            let choice = choice(s);
            let accept = Accept { text: true, ..Accept::POINT };
            let turn = ecad_electrical::continuations::direction_word(choice.direction.other());
            let keys: &[&str] = if choice.one { &["TwoEnds", turn, "List"] } else { &["OneEnd", "List"] };
            if !self.next.is_empty() {
                let words = "Press Enter to put it on what is selected, or click a wire, a cable or a free place";
                return Prompt::new(words, accept).kw(keys).named(ENDS);
            }
            let p = Prompt::new("Click a wire, a cable or a free place, or type a cable or a name", accept).kw(keys).named(ENDS);
            return match &self.waiting {
                Some((_, tag)) => p.default(tag.clone()).offer(vec![tag.clone()]),
                None => p,
            };
        };
        if self.two(s) {
            return Prompt::new("Specify reference point", Accept::POINT).kw(&["Undo"]);
        }
        let Some(direction) = self.direction else {
            return Prompt::new("Does it leave here (To) or arrive here (From)?", Accept::TEXT)
                .kw(&["To", "From", "Undo"])
                .default(ecad_electrical::continuations::direction_word(self.way(s)).to_string());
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
            _ => match self.at {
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
        if !in_range(cursor) {
            return Vec::new();
        }
        if let Some(first) = &self.first {
            if first.cable.is_some() {
                return Vec::new();
            }
            let mut out = arrow_at(s, first.direction.other(), pt(cursor));
            if let FirstEnd::New(at) = first.end
                && read(s, |_, page| Ok(page == first.page)).unwrap_or(false)
            {
                out.extend(arrow_at(s, first.direction, at));
            }
            return out;
        }
        if self.what.is_none() {
            let choice = choice(s);
            return match under(s, cursor).filter(|_| choice.one) {
                Some(What::Wire { at, .. }) => arrow_at(s, choice.direction, at.unwrap_or(pt(cursor))),
                _ => Vec::new(),
            };
        }
        let (Some(direction), Some(link)) = (self.direction, &self.link) else { return Vec::new() };
        if let Link::Name(_) | Link::Later = link {
            return arrow_at(s, direction, pt(cursor));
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
        if !in_range(cursor) {
            return Vec::new();
        }
        if let Some(first) = self.first.as_ref().filter(|f| f.cable.is_some()) {
            return ring_and_text(s, pt(cursor), &first.place, false, false);
        }
        if self.what.is_none() && choice(s).one {
            let Some(What::Cable(k)) = under(s, cursor) else { return Vec::new() };
            let at = read(s, |p, page| Ok(rules::past_loose_ends(p.ledger.document(), page, k, Some(pt(cursor))))).ok().flatten();
            let Ok((text, orphan)) = read(s, |p, _| Ok(rules::next_text(p.ledger.document(), None))) else { return Vec::new() };
            return at.map(|at| ring_and_text(s, at, &text, orphan, false)).unwrap_or_default();
        }
        let Some(Link::End(link)) = &self.link else { return Vec::new() };
        let Ok((text, orphan)) = read(s, |p, _| Ok(rules::next_text(p.ledger.document(), *link))) else { return Vec::new() };
        match self.at {
            None => ring_and_text(s, pt(cursor), &text, orphan, false),
            Some(at) => ring_and_text(s, at, &text, orphan, cursor.x > at.x),
        }
    }
}
