//! A reference changed after it was added: turned between To and From, and a cable's end linked to another one or to none.
//! `setprop` writes both ([`crate::properties::commands`]).

use std::collections::BTreeMap;

use ecad_model::geometry::units::Radians;
use ecad_model::objects::aid::ReferenceDirection;
use ecad_model::{Aid, AidId, Document, Form, ItemKind, Op, PointKey, Representation, RepresentationId, RouteEnd, Subject};

use crate::continuations::DIRECTION_KEY;
use crate::error::CmdError;
use crate::references::cables;

/// The `setprop` key of the end a cable's reference is linked to.
pub const LINK_KEY: &str = "link";
/// What the link of an end linked to none is.
pub const NO_LINK: &str = "none";

/// A change of a cable's reference end: its ops, and what to tell the person.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct EndChange {
    pub ops: Vec<Op>,
    pub message: Option<String>,
}

/// `To` or `From` as typed.
///
/// # Errors
/// Anything else.
pub(crate) fn direction_typed(value: Option<&str>) -> Result<ReferenceDirection, CmdError> {
    value
        .and_then(|v| <ReferenceDirection as ecad_model::Word>::parse(v.trim().to_ascii_lowercase().as_str()))
        .ok_or(CmdError::refused("A reference is `To` (it leaves here) or `From` (it arrives here)."))
}

/// The ends cable reference `reference` may be linked to, each with its words (`2-C-4  page 2 "Field"`): the one it is
/// linked to now, then those of its cable going the other way that wait for theirs.
pub fn link_choices(doc: &Document, reference: RepresentationId) -> Vec<(String, RepresentationId)> {
    let Some(Subject::Cable(cable)) = doc.representations().get(&reference).map(|r| r.subject) else { return Vec::new() };
    let all = ecad_model::connectivity::derive::cable_references_of(doc, &[cable].into());
    let Some(this) = all.iter().find(|r| r.reference == reference) else { return Vec::new() };
    let mine = |r: &&ecad_model::connectivity::derive::CableReference| this.partners.contains(&r.reference);
    let waits = |r: &&ecad_model::connectivity::derive::CableReference| r.orphan && r.reference != reference && r.direction != this.direction;
    named(doc, all.iter().filter(mine).chain(all.iter().filter(waits)))
}

/// Ends with their words; of those with the same, each after the first with its count.
pub fn named<'a>(
    doc: &Document, ends: impl IntoIterator<Item = &'a ecad_model::connectivity::derive::CableReference>,
) -> Vec<(String, RepresentationId)> {
    let mut said: BTreeMap<String, usize> = BTreeMap::new();
    ends.into_iter()
        .map(|r| {
            let words = format!("{}  {}", r.locator(), cables::page_words(doc, r.page));
            let n = said.entry(words.clone()).or_default();
            *n += 1;
            (if *n > 1 { format!("{words} ({n})") } else { words }, r.reference)
        })
        .collect()
}

/// `setprop {reference, key, value}`: a cable end's `direction` (an end it is linked to turns with it) or `link` (another
/// end by its ID or its words, or none).
///
/// # Errors
/// No such reference end, a key it does not have, a value that names nothing, or an end that has another already.
pub(crate) fn plan_end_prop(doc: &Document, reference: RepresentationId, key: &str, value: Option<&str>) -> Result<EndChange, CmdError> {
    let this = cables::reference_of(doc, reference).ok_or(CmdError::NotFound(ecad_model::Noun::Reference))?;
    match key {
        DIRECTION_KEY => {
            let direction = direction_typed(value)?;
            let mut out = Reps::new(doc);
            out.end(reference, |d, _| *d = direction);
            for p in &this.partners {
                out.end(*p, |d, _| *d = direction.other());
            }
            let ops = out.ops();
            let message = (!ops.is_empty() && !this.orphan)
                .then(|| format!("Its other end at {} is now a {} reference.", this.text, crate::continuations::direction_word(direction.other())));
            Ok(EndChange { ops, message })
        }
        LINK_KEY => {
            let typed = value.map(str::trim).filter(|v| !v.is_empty() && !v.eq_ignore_ascii_case(NO_LINK));
            let to = typed
                .map(|v| {
                    let by_words = || link_choices(doc, reference).into_iter().find(|(w, _)| w == v).map(|(_, r)| r);
                    RepresentationId::parse(v).or_else(by_words).ok_or(CmdError::NotFound(ecad_model::Noun::Reference))
                })
                .transpose()?;
            if this.partners.as_slice() == to.as_slice() {
                return Ok(EndChange::default());
            }
            if let Some(to) = to {
                cables::waiting(doc, this.page, this.cable, this.direction, Some(to))?;
            }
            Ok(relink(doc, &this, to))
        }
        _ => Err(CmdError::refused(format!("A cable's reference has a `{DIRECTION_KEY}` and a `{LINK_KEY}`, not `{key}`."))),
    }
}

/// `this` linked to `to` alone. Cores that go on through it and an end it leaves are parted there: the arriving side lets go
/// of its lines, the leaving side keeps its cores.
fn relink(doc: &Document, this: &ecad_model::connectivity::derive::CableReference, to: Option<RepresentationId>) -> EndChange {
    let mut reps = Reps::new(doc);
    reps.end(this.reference, |_, link| *link = to);
    let mut parted = Vec::new();
    for p in &this.partners {
        reps.end(*p, |_, link| *link = link.filter(|l| *l != this.reference));
        let arrives = if this.direction == ReferenceDirection::From { this.reference } else { *p };
        let holds = |r: &RepresentationId| doc.representations().get(r).filter(|r| !r.connection_points.is_empty()).cloned();
        // Only cores that go on through both are parted.
        if let (Some(rep), Some(_)) = (holds(&arrives), holds(if arrives == *p { &this.reference } else { p }))
            && !parted.iter().any(|(r, _)| *r == arrives)
        {
            parted.push((arrives, rep));
        }
    }
    let mut ops = Vec::new();
    cables::reference_erase_followups(doc, &parted, &mut ops);
    for (r, _) in &parted {
        reps.change(*r, |r| r.connection_points.clear());
    }
    ops.extend(reps.ops());
    let message = (!parted.is_empty()).then(|| {
        format!("Its wires no longer go on to {}. To draw them where they arrive now, add a From reference linked to the To end.", this.text)
    });
    EndChange { ops, message }
}

/// Reference ends as changed so far, one op each at the end.
struct Reps<'a> {
    doc: &'a Document,
    after: BTreeMap<RepresentationId, Representation>,
}

impl<'a> Reps<'a> {
    fn new(doc: &'a Document) -> Reps<'a> {
        Reps { doc, after: BTreeMap::new() }
    }

    fn change(&mut self, id: RepresentationId, f: impl FnOnce(&mut Representation)) {
        if let Some(r) = self.after.get_mut(&id) {
            f(r);
        } else if let Some(mut r) = self.doc.representations().get(&id).cloned() {
            f(&mut r);
            self.after.insert(id, r);
        }
    }

    fn end(&mut self, id: RepresentationId, f: impl FnOnce(&mut ReferenceDirection, &mut Option<RepresentationId>)) {
        self.change(id, |r| {
            if let Form::CableEnd { direction, link } = &mut r.form {
                f(direction, link);
            }
        });
    }

    fn ops(self) -> Vec<Op> {
        let doc = self.doc;
        let changed = self.after.into_iter().filter_map(|(id, after)| {
            let before = doc.representations().get(&id)?;
            (*before != after).then(|| Op::ModifyRepresentation { id, before: before.clone(), after })
        });
        changed.collect()
    }
}

/// The ops that make arrow `a` a `direction` one: stored, and the arrow turned about its middle when its wire is at the
/// wrong end of it, so the wire stays where it is and meets the head instead of the tail, or back.
///
/// # Errors
/// `a` is no reference arrow.
pub(crate) fn turn_arrow(doc: &Document, a: AidId, direction: ReferenceDirection) -> Result<Vec<Op>, CmdError> {
    let no_arrow = || CmdError::refused(crate::continuations::NO_SUCH_ARROW);
    let before = doc.aids().get(&a).ok_or_else(no_arrow)?;
    let Aid::Continuation { name, caption, direction: was } = before else { return Err(no_arrow()) };
    let mut ops = Vec::new();
    if *was != Some(direction) {
        let after = Aid::Continuation { name: name.clone(), caption: caption.clone(), direction: Some(direction) };
        ops.push(Op::ModifyAid { id: a, before: before.clone(), after });
    }
    let point = |key: &str| doc.connection_points_of(a).find(|(_, p)| p.key.as_ref() == Some(&PointKey::def(key))).map(|(id, _)| id);
    let (Some(tail), Some(tip)) = (point("1"), point("2")) else { return Ok(ops) };
    let wired = |t| doc.routes_at(t).next().is_some();
    let drawn = match (wired(tail), wired(tip)) {
        (true, _) => ReferenceDirection::To,
        (false, true) => ReferenceDirection::From,
        (false, false) => was.unwrap_or(ReferenceDirection::To),
    };
    if drawn == direction {
        return Ok(ops);
    }
    for (_, r) in doc.representations_of(Subject::Aid(a)) {
        let Some((id, item)) = r.items.first().and_then(|i| Some((*i, doc.items().get(i)?))) else { continue };
        let ItemKind::Symbol(s) = &item.kind else { continue };
        let Some(def) = doc.definitions().get(&s.definition) else { continue };
        let mut after = item.clone();
        if let ItemKind::Symbol(x) = &mut after.kind {
            x.placement.origin = s.placement.apply(crate::continuations::tip_local(def));
            x.placement.rotation = Radians(s.placement.rotation.0 + std::f64::consts::PI);
        }
        ops.push(Op::ModifyItem { id, before: item.clone(), after });
    }
    let lines: std::collections::BTreeSet<_> = doc.routes_at(tail).chain(doc.routes_at(tip)).collect();
    for id in lines {
        let Some(before) = doc.routes().get(&id) else { continue };
        let mut after = before.clone();
        for e in &mut after.ends {
            match e.point() {
                Some(t) if t == tail => *e = RouteEnd::Point(tip),
                Some(t) if t == tip => *e = RouteEnd::Point(tail),
                _ => {}
            }
        }
        ops.push(Op::ModifyRoute { id, before: before.clone(), after });
    }
    Ok(ops)
}
