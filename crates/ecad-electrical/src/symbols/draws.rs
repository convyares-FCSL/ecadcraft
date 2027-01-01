//! `symboldraws`: what one placed symbol draws of a symbol that draws itself, and where its device's contacts are closed.
//!
//! # Semantics
//! - How many, and which contacts, are the placed symbol's: another copy of the same device keeps its own.
//! - The positions a contact is closed in are the device's, and hold for every copy of it.
//! - What is as the symbol says is not stored, so it follows the symbol when that is changed.
//! - A connection point with a wire on it never goes: the change is refused, naming the wire. All of it is one step to undo.
//!
//! Excludes: what the symbol itself starts with (`symboledit`), and what is drawn for it ([`ecad_model::objects::smart`]).

use std::collections::{BTreeMap, BTreeSet};

use ecad_model::objects::smart::{Draws, MOST, contact_way};
use ecad_model::{Document, IdAllocator, ItemKind, Op, RepresentationId, Subject};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::commands::{moved_to, row};
use crate::commands::input::Bounded;
use crate::commands::run::{Cx, Generic, Outcome, Reply, Request};
use crate::error::CmdError;

/// Changes what a placed symbol draws: how many of what repeats, which of its contacts, and the positions its device's contacts are closed in. What is
/// left out stays. Refused when a connection point with a wire on it would go.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DrawsParams {
    /// The placed symbol (its representation ID).
    pub copy: RepresentationId,
    /// How many of what repeats.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub count: Option<usize>,
    /// The contacts drawn here, by their numbers from 1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub contacts: Option<Bounded<usize, 0, MOST>>,
    /// The positions contacts are closed in, counted from 0, by the contacts' numbers from 1: `{"1": [0, 2]}`. For the whole device.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub closed_in: Option<BTreeMap<String, Vec<u32>>>,
}

/// What `symboldraws` answers: what is drawn there now.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq, Eq)]
pub struct DrawsReply {
    pub copy: RepresentationId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub count: Option<usize>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub contacts: Vec<usize>,
    /// Its connection points.
    pub points: usize,
}
impl Reply for DrawsReply {}

/// `symboldraws`.
pub enum Symboldraws {}
impl Request for Symboldraws {
    const ID: &'static str = "symboldraws";
    type Params = DrawsParams;
    type Reply = DrawsReply;
}

impl Generic for Symboldraws {
    const TITLE: &'static str = "Change What a Symbol Draws";

    fn run(p: DrawsParams, cx: &mut Cx<'_>) -> Result<Outcome<DrawsReply>, CmdError> {
        let copy = p.copy;
        let (label, ops) = plan(cx.doc, cx.ids, p)?;
        Ok(Outcome::edit_then(label, ops, move |doc| now(doc, copy)))
    }
}

fn now(doc: &Document, copy: RepresentationId) -> DrawsReply {
    let r = doc.representations().get(&copy);
    let points = r.map_or(0, |r| doc.points_of_symbol(r).len());
    let (count, contacts) = r.and_then(|r| shown(doc, r)).map_or((None, Vec::new()), |s| (s.count, s.contacts));
    DrawsReply { copy, count, contacts, points }
}

/// What a placed symbol draws of a symbol that draws itself, as it is shown to a person.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Shown {
    /// How many of what repeats, where something does.
    pub count: Option<usize>,
    /// How many there may be.
    pub allowed: Vec<usize>,
    /// The contacts that are drawn here, by their numbers from 1, and how many the symbol has.
    pub contacts: Vec<usize>,
    pub ready: usize,
    /// The names of the positions, and those each contact is closed in, for a switch that turns.
    pub positions: Vec<String>,
    pub closed_in: Vec<Vec<u32>>,
}

/// What `r` draws, where its symbol draws itself.
pub fn shown(doc: &Document, r: &ecad_model::Representation) -> Option<Shown> {
    let ItemKind::Symbol(inst) = &doc.items().get(r.items.first()?)?.kind else { return None };
    let symbol = doc.definitions().get(&inst.definition)?;
    let smart = symbol.smart.as_deref()?;
    let said = doc.said_of(r);
    let f = said.map_or_else(|| symbol.behaviour.main.clone(), |s| symbol.behaviour.with(s).main);
    let ways: Vec<Vec<u32>> = (0..MOST).map_while(|n| contact_way(&f, n)).map(|w| w.closed_in.clone()).filter(|_| smart.contacts.is_some()).collect();
    let all: BTreeSet<usize> = (1..=ways.len()).collect();
    Some(Shown {
        count: smart.repeat.as_ref().map(|x| r.draws.count.unwrap_or(x.count)),
        allowed: smart.repeat.as_ref().map(|x| x.allowed.all()).unwrap_or_default(),
        contacts: r.draws.contacts.clone().unwrap_or(all).into_iter().collect(),
        ready: ways.len(),
        positions: if smart.contacts.is_some() { f.figures.position_names.iter().map(ToString::to_string).collect() } else { Vec::new() },
        closed_in: ways,
    })
}

/// The steps that make a placed symbol draw what `p` asks for, and what they are called.
///
/// # Errors
/// That is no placed symbol of a device that draws itself; it may not draw so many; a point that would go has a wire; nothing would change.
pub fn plan(doc: &Document, ids: &mut IdAllocator, p: DrawsParams) -> Result<(String, Vec<Op>), CmdError> {
    let not_placed = || CmdError::refused("That is not a placed symbol.");
    let r = doc.representations().get(&p.copy).ok_or_else(not_placed)?;
    let item = *r.items.first().ok_or_else(not_placed)?;
    let Some(ItemKind::Symbol(inst)) = doc.items().get(&item).map(|i| &i.kind) else { return Err(not_placed()) };
    let symbol = doc.definitions().get(&inst.definition).ok_or_else(not_placed)?;
    let f = &symbol.behaviour.main;
    let smart = symbol.smart.as_deref().ok_or_else(|| CmdError::refused(format!("{} draws the same wherever it is placed.", symbol.name)))?;
    let Subject::Device(device) = r.subject else { return Err(CmdError::refused("Only a device's symbol can draw more or fewer.")) };
    let tag = crate::devices::tags::tag_words(doc, device);

    let draws =
        Draws { count: p.count.or(r.draws.count), contacts: p.contacts.map(|c| c.0.into_iter().collect()).or_else(|| r.draws.contacts.clone()) };
    if let Some(why) = draws.problem(Some(smart), f) {
        return Err(CmdError::refused(format!("{tag} {why}.")));
    }
    // What is as the symbol starts is not stored.
    let draws = draws.on(smart, f);
    let mut ops = Vec::new();
    if draws != r.draws {
        let change = row(doc, item, p.copy, inst.definition, symbol, symbol, Some(&draws)).ok_or_else(not_placed)?;
        if let Some(clash) = &change.clash {
            return Err(CmdError::refused(format!("{tag} can't be drawn so: {clash}")));
        }
        ops = moved_to(doc, ids, &[&change], inst.definition, symbol, Some(&draws))?;
    }
    if let Some(closed) = p.closed_in {
        ops.extend(closed_in(doc, device, symbol, &tag, closed)?);
    }
    if ops.is_empty() {
        return Err(CmdError::refused("Nothing changed."));
    }
    Ok((format!("Change what {tag} draws"), ops))
}

/// The op that has the contacts of `device` closed where `closed` says.
fn closed_in(
    doc: &Document, device: ecad_model::DeviceId, symbol: &ecad_model::Definition, tag: &str, closed: BTreeMap<String, Vec<u32>>,
) -> Result<Option<Op>, CmdError> {
    let before = doc.devices().get(&device).ok_or_else(|| CmdError::refused("The symbol's device is gone."))?;
    let mut said = before.behaviour.as_deref().cloned().unwrap_or_default();
    let figures = said.main.figures.over(&symbol.behaviour.main.figures);
    let positions = figures.count_positions().ok_or_else(|| CmdError::refused(format!("{tag} has no positions.")))?;
    for (number, at) in closed {
        let way = number.parse::<usize>().ok().and_then(|n| Some((n, contact_way(&symbol.behaviour.main, n.checked_sub(1)?)?)));
        let (n, way) = way.ok_or_else(|| CmdError::refused(format!("{tag} has no contact {number}.")))?;
        if let Some(p) = at.iter().find(|p| **p >= positions) {
            return Err(CmdError::refused(format!("{tag} has {positions} positions, counted from 0, and none is {p}.")));
        }
        let at: BTreeSet<u32> = at.into_iter().collect();
        if at.iter().eq(way.closed_in.iter().collect::<BTreeSet<_>>()) {
            said.main.closed_in.remove(&n);
        } else {
            said.main.closed_in.insert(n, at.into_iter().collect());
        }
    }
    let after = ecad_model::Device { behaviour: (!said.is_empty()).then(|| Box::new(said)), ..before.clone() };
    Ok((after != *before).then(|| Op::ModifyDevice { id: device, before: before.clone(), after }))
}
