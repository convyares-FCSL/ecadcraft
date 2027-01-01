//! `terminaltype`: what the project's terminal types say, and types of one's own.
//!
//! # Semantics
//! - It edits the project's copy of a type ([`crate::terminal_strips::type_records`]), never a library. So it changes each terminal of that type
//!   in this project, and no other project. A type that no terminal uses yet is copied first, and stays.
//! - `new` makes a type of the project's own, like the one named. `delete` takes one out that nothing uses.
//! - The wires go by what the symbol joins inside. So a type always has the levels, decks and bridges of its symbol: naming other ones takes the
//!   built-in symbol that has them, and naming a symbol takes what it has. Each terminal drawn is drawn again as that symbol where it is, with
//!   its wires, as `stripposition` with `type` does.
//! - A level that is drawn, or that a jumper bar joins, is never taken away.

use std::collections::BTreeSet;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use ecad_model::geometry::units::{Amps, Volts};
use ecad_model::naming::text::Text;
use ecad_model::objects::devices::TerminalTypeRef;
use ecad_model::objects::styles::terminal::{MAX_WORD, TERMINAL_TYPE_KEY, TerminalType};
use ecad_model::objects::styles::{StyleBody, StyleName};
use ecad_model::objects::wire_range::WireRange;
use ecad_model::{DeviceId, Document, IdAllocator, ObjectRef, Op, StyleCatalogue, StyleLayer, StyleRecord};

use super::levels_apart::Redrawn;
use crate::commands::input::nullable;
use crate::commands::request::{Reply, Request};
use crate::commands::run::{Cx, Generic, Outcome};
use crate::error::CmdError;
use crate::terminal_strips::terminal_blocks::{self as tt, BlockType, TypeWord};
use crate::terminal_strips::{strip_of, type_records};

/// Changes what a terminal type of the project says, for every terminal of that type: its names, its levels, what is joined inside, its
/// symbol, its rating and the wires it takes. Or makes a type of the project's own (`new`), or takes one out (`delete`). One transaction.
#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TerminaltypeParams {
    /// The type: its code (`x2`), its name or `Feedthrough`.
    #[serde(rename = "type")]
    pub ty: TypeWord,
    /// Make a type of the project's own with this name, like `type`. The other values are for the new one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub new: Option<String>,
    /// Take the type out of the project. Only one that nothing uses.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub delete: Option<bool>,
    /// Its name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// What it is called in a sentence and over a plan: `two-level`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub short_name: Option<String>,
    /// What a count of terminals names it by: `x2` in `12+4x2`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
    /// The name of each level of one deck, level 1 first.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub levels: Option<Vec<String>>,
    /// The levels joined inside, by number: `[[1, 2]]`. Empty: none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bridged: Option<Vec<Vec<u8>>>,
    /// The level that is PE (null: none).
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub pe_level: Option<Option<u8>>,
    /// The built-in symbol of the whole terminal: `terminal_block2`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub symbol: Option<String>,
    /// Its rated current, in A (null: not known).
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub rated_current: Option<Option<f64>>,
    /// Its rated voltage, in V (null: not known).
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub rated_voltage: Option<Option<f64>>,
    /// The sizes of wire a clamp takes, where its part says none: `0.14-4`, `26-12 AWG` (null: not known).
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub wire_sizes: Option<Option<String>>,
}

/// `terminaltype`'s answer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct TerminaltypeReply {
    /// The type's reference, which names it in `type` too.
    #[serde(rename = "type")]
    pub kind: String,
    /// What a count of terminals names it by.
    pub code: String,
    /// The strips with a terminal of it.
    pub strips: usize,
    /// What to tell the person.
    pub message: String,
}
impl Reply for TerminaltypeReply {}

/// `terminaltype`: edit, make or delete a terminal type of the project.
pub enum Terminaltype {}
impl Request for Terminaltype {
    const ID: &'static str = "terminaltype";
    type Params = TerminaltypeParams;
    type Reply = TerminaltypeReply;
}

/// The strips that have a terminal, a part or a count of type `t`.
fn strips_with(doc: &Document, t: TerminalTypeRef) -> Vec<DeviceId> {
    let device = |o| if let ObjectRef::Device(d) = o { Some(d) } else { None };
    doc.style_users(TERMINAL_TYPE_KEY, &t.style().text()).filter_map(device).collect()
}

/// `text` as a word of a type; `None` when it is empty.
fn word(what: &str, text: &str) -> Result<Option<Text<MAX_WORD>>, CmdError> {
    let t = text.trim();
    if t.is_empty() { Ok(None) } else { Text::new(t).map(Some).map_err(|e| CmdError::refused(format!("The {what}: {e}."))) }
}

fn named(text: &str) -> Result<StyleName, CmdError> {
    StyleName::new(text.trim()).map_err(|e| CmdError::refused(format!("The name: {e}.")))
}

/// A rating of more than zero and at most `max`.
fn rated(what: &str, value: Option<f64>, max: f64) -> Result<Option<f64>, CmdError> {
    match value {
        Some(x) if !(x.is_finite() && x > 0.0 && x <= max) => Err(CmdError::refused(format!("The {what} is more than 0 and at most {max}."))),
        x => Ok(x),
    }
}

/// Put what `p` says on `t`, a type now drawn as `now`.
fn changed(p: &TerminaltypeParams, now: &'static BlockType, t: &mut TerminalType) -> Result<(), CmdError> {
    if let Some(x) = &p.short_name {
        t.short_name = word("short name", x)?;
    }
    if let Some(x) = &p.code {
        let sound = x.chars().all(|c| c.is_ascii_alphanumeric()) && x.starts_with(|c: char| c.is_ascii_alphabetic()) && x.len() <= 8;
        if !sound {
            return Err(CmdError::refused("A code is up to 8 letters and digits, a letter first."));
        }
        t.code = word("code", x)?;
    }
    if let Some(x) = p.rated_current {
        t.rated_current = rated("rated current", x, ecad_model::objects::devices::motor::MAX_CURRENT_AMPS)?.map(Amps);
    }
    if let Some(x) = p.rated_voltage {
        t.rated_voltage = rated("rated voltage", x, ecad_model::objects::devices::motor::MAX_VOLTAGE_VOLTS)?.map(Volts);
    }
    if let Some(x) = &p.wire_sizes {
        t.wire_sizes = match x.as_deref().map(str::trim).filter(|x| !x.is_empty()) {
            None => None,
            Some(x) => Some(WireRange::parse(x).ok_or(CmdError::refused("The wire sizes are the thinnest and the thickest: 0.14-4, 26-12 AWG."))?),
        };
    }
    structure(p, now, t)?;
    if let Some(level) = p.pe_level {
        t.pe_level = level;
    }
    let count = t.levels.len().max(1) * usize::from(t.decks.unwrap_or(1));
    if t.pe_level.is_some_and(|n| n == 0 || usize::from(n) > count) {
        return Err(CmdError::refused(format!("The PE level is one of its {count}.")));
    }
    Ok(())
}

/// Put the symbol, the levels and the bridges that `p` names on `t`, which agree with each other afterwards.
fn structure(p: &TerminaltypeParams, now: &'static BlockType, t: &mut TerminalType) -> Result<(), CmdError> {
    if p.symbol.is_none() && p.levels.is_none() && p.bridged.is_none() {
        return Ok(());
    }
    let mut names = Vec::new();
    for l in p.levels.iter().flatten() {
        let sound = (1..=6).contains(&l.trim().chars().count()) && !l.contains(['.', ',', '/']) && !l.trim().contains(char::is_whitespace);
        if !sound || names.iter().any(|x: &String| x.eq_ignore_ascii_case(l.trim())) {
            return Err(CmdError::refused("A level's name is 1 to 6 characters without dots, commas or spaces, and each level has another."));
        }
        names.push(l.trim().to_string());
    }
    if p.levels.is_some() && names.is_empty() {
        return Err(CmdError::refused("A terminal has at least one level."));
    }
    // What is joined inside reads the same whatever order it was written in.
    let sorted = |of: &[Vec<u8>]| -> BTreeSet<Vec<u8>> {
        let one = |g: &Vec<u8>| g.iter().copied().collect::<BTreeSet<u8>>().into_iter().collect::<Vec<u8>>();
        of.iter().map(one).filter(|g| g.len() > 1).collect()
    };
    let symbol: &BlockType = match &p.symbol {
        Some(key) => tt::TYPES.iter().find(|x| x.key_word() == key.trim()).ok_or_else(|| {
            let words: Vec<&str> = tt::TYPES.iter().map(BlockType::key_word).collect();
            CmdError::refused(format!("No built-in symbol of a terminal is called so: write {}.", words.join(", ")))
        })?,
        None => {
            let levels = if p.levels.is_some() { names.len() } else { now.levels.len() };
            let bridges = sorted(p.bridged.as_deref().unwrap_or(&now.bridges));
            let fits = |x: &&BlockType| x.levels.len() == levels && x.decks == now.decks && x.breaks == now.breaks && sorted(&x.bridges) == bridges;
            // Its own symbol where that still says it: PE and feed-through differ in nothing else.
            let own = tt::by_key(now.key).filter(|x| fits(x));
            own.or_else(|| tt::TYPES.iter().find(fits)).ok_or(CmdError::refused(
                "No built-in symbol of a terminal has those levels and bridges, and the wires go by the symbol. Draw it as terminals of their own.",
            ))?
        }
    };
    let asked = p.bridged.as_deref().map(sorted);
    if p.levels.is_some() && names.len() != symbol.levels.len() || asked.is_some_and(|b| b != sorted(&symbol.bridges)) {
        return Err(CmdError::refused(format!("The symbol {} has other levels or bridges than those.", symbol.key_word())));
    }
    let other = symbol.levels.len() != now.levels.len();
    t.symbol = Some(crate::symbols::catalogue::starter(symbol.key).symbol());
    t.decks = (symbol.decks > 1).then(|| u8::try_from(symbol.decks).unwrap_or(1));
    t.bridged = symbol.bridges.clone();
    t.breaks = symbol.breaks;
    if p.levels.is_none() && other {
        names = symbol.levels.iter().map(ToString::to_string).collect();
    }
    if p.levels.is_some() || other {
        let words: Result<Vec<_>, _> = names.iter().map(|l| Text::new(l)).collect();
        t.levels = words.map_err(|e| CmdError::refused(format!("A level's name: {e}.")))?;
    }
    if symbol.key != now.key {
        t.pe_level = symbol.pe_level.and_then(|n| u8::try_from(n).ok());
    }
    Ok(())
}

/// The ops that draw each terminal of type `was` again as `to`.
///
/// # Errors
/// A level that `to` does not have is drawn or joined by a bar, or a terminal is drawn as one symbol.
fn drawn_again(doc: &Document, ids: &mut IdAllocator, was: &BlockType, to: &'static BlockType) -> Result<Vec<Op>, CmdError> {
    let strips: Vec<(DeviceId, String)> = strips_with(doc, was.id).into_iter().map(|c| (c, crate::devices::tags::tag_words(doc, c))).collect();
    let Some((first, tag)) = strips.first() else { return Ok(Vec::new()) };
    let mut draw = Redrawn::new(doc, ids, *first, tag);
    for (c, tag) in &strips {
        draw.go_to(*c, tag);
        let Some(strip) = strip_of(doc, *c) else { continue };
        for (id, b) in strip.blocks().filter(|(_, b)| b.terminal_type == was.id) {
            let joins =
                |j: &&ecad_model::connectivity::jumper_bars::JumperBar| j.ends.iter().any(|e| e.item == id && u32::from(e.level) > to.count());
            if strip.jumper_bars.values().any(|j| joins(&j)) {
                return Err(CmdError::refused(format!("A jumper bar joins a level of {tag}:{} that goes. Take it off the bar first.", b.label)));
            }
        }
        for p in tt::positions(doc, *c).iter().filter(|p| *p.ty == *was) {
            if p.levels.keys().any(|n| *n > to.count()) {
                return Err(CmdError::refused(format!("A level of {tag}:{} that goes is drawn. Make it a terminal of its own first.", p.label)));
            }
            draw.position(p, |n| (to, n, p.label.clone()))?;
        }
    }
    Ok(draw.done())
}

/// `delete`: the type goes out of the project.
fn deleted(doc: &Document, ty: &'static BlockType) -> Result<Outcome<TerminaltypeReply>, CmdError> {
    let name = ty.name;
    let record =
        doc.terminal_type_record(ty.id).ok_or_else(|| CmdError::refused(format!("The project has no copy of {name}: it is the program's.")))?;
    let used = strips_with(doc, ty.id);
    if let Some(c) = used.first() {
        let on = crate::devices::tags::tag_words(doc, *c);
        return Err(CmdError::refused(format!("{on} uses {name}. Give its terminals another type first.")));
    }
    if doc.settings().strips.types().any(|t| t == ty.id) {
        return Err(CmdError::refused(format!("The project's strip defaults have a part for {name}. Clear it first.")));
    }
    let op = Op::SetStyle {
        layer: StyleLayer::Project,
        catalogue: StyleCatalogue::TerminalType,
        id: ty.id.style(),
        before: Some(record.clone()),
        after: None,
    };
    let message = format!("Took the terminal type {name} out of the project.");
    let answer = TerminaltypeReply { kind: ty.id.to_string(), code: ty.offer.to_string(), strips: 0, message: message.clone() };
    Ok(Outcome::edit(format!("Delete terminal type {name}"), vec![op], answer).echo(Some(message)))
}

impl Generic for Terminaltype {
    const TITLE: &'static str = "Terminal Type";

    fn run(p: TerminaltypeParams, cx: &mut Cx<'_>) -> Result<Outcome<TerminaltypeReply>, CmdError> {
        let doc = cx.doc;
        let ty = p.ty.find(doc)?;
        if p.delete == Some(true) {
            return deleted(doc, ty);
        }
        let stored = doc.terminal_type_record(ty.id);
        let of = stored.cloned().or_else(|| type_records::record(ty)).ok_or(CmdError::refused("That terminal type can't be read."))?;
        let StyleBody::TerminalType(mut body) = of.body.clone() else { return Err(CmdError::refused("That terminal type can't be read.")) };
        let (id, before, mut after) = match &p.new {
            Some(name) => {
                let id = cx.ids.fresh::<u128>();
                // Its code is its own: one that is taken gets a number.
                body.code = None;
                (TerminalTypeRef(id), None, StyleRecord { name: Some(named(name)?), ..StyleRecord::new("", StyleBody::TerminalType(body.clone())) })
            }
            None => (ty.id, stored.cloned(), of.clone()),
        };
        if let Some(name) = &p.name {
            after.name = Some(named(name)?);
        }
        if let Some(code) = &p.code {
            if id == tt::feedthrough().id {
                return Err(CmdError::refused("A bare number counts feed-through terminals, so they have no code."));
            }
            if let Some(x) = tt::types(doc).iter().find(|x| x.id != id && x.offer.eq_ignore_ascii_case(code.trim())) {
                return Err(CmdError::refused(format!("{code} counts the type {} already.", x.name)));
            }
        }
        changed(&p, ty, &mut body)?;
        after.body = StyleBody::TerminalType(body);
        let to = tt::read(doc, id, &after).ok_or(CmdError::refused("No built-in symbol draws that terminal type."))?;
        let mut ops = Vec::new();
        if before.as_ref() != Some(&after) {
            ops.push(Op::SetStyle {
                layer: StyleLayer::Project,
                catalogue: StyleCatalogue::TerminalType,
                id: id.style(),
                before,
                after: Some(after),
            });
        }
        let strips = if p.new.is_some() { 0 } else { strips_with(doc, id).len() };
        if p.new.is_none() && to.starter_key(None) != ty.starter_key(None) {
            ops.extend(drawn_again(doc, cx.ids, ty, to)?);
        }
        let on = match strips {
            0 => String::new(),
            1 => " One strip has terminals of it.".to_string(),
            n => format!(" {n} strips have terminals of it."),
        };
        let (label, message) = match (&p.new, ops.is_empty()) {
            (Some(_), _) => (format!("New terminal type {}", to.name), format!("Made the terminal type {}.", to.name)),
            (None, true) => (String::new(), format!("The terminal type {} says that already.", to.name)),
            (None, false) => (format!("Edit terminal type {}", to.name), format!("Changed the terminal type {}.{on}", to.name)),
        };
        let answer = TerminaltypeReply { kind: id.to_string(), code: to.type_word(), strips, message: message.clone() };
        Ok(Outcome::edit_if_any(label, ops, answer).echo(Some(message)))
    }
}
