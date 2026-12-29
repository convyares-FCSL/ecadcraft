// Adapted from CADCraft, Copyright (c) 2026 ArtCraft Team and the CADCraft contributors, MIT OR Apache-2.0.
//! Cut, copy and paste. Every open drawing shares the clipboard.
//!
//! # Semantics
//! - What is copied brings the layers, line types, text styles and blocks it uses, nested blocks too. A name the drawing it is
//!   pasted into has already keeps that drawing's definition; a generated block (`*…`) gets a new name instead.
//! - Without a base point the lower left corner of what was copied is it.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc as Shared;

use serde_json::{Value, json};

use super::params::{bad, hex, point_param, point_req, say, targets};
use super::select::{SelectPhase, Selected, is_locked};
use super::then::{MOST_SHOWN, SelectThen, Then, copy_groups, has_owner};
use crate::own::doc::{Drawing, Entity, EntityKind, Handle, NamedList, Paragraph, entity_bounds};
use crate::own::geom::{Bounds2, Mat3, Vec2};
use crate::own::session::{Accept, ClipboardCopy, CommandSpec, Drag, Input, Interactive, Prompt, Result, Session, Source, Step, has_doc};

/// What was copied.
#[derive(Clone, Debug)]
pub struct Clip {
    /// The shapes, and what they use.
    pub drawing: Drawing,
    pub base: Vec2,
    /// Counts the copies made.
    pub serial: u64,
}

pub(super) fn specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec::new("cutclip", "Cut", |s, p| cut(s, p, None))
            .menu(&["Edit", "Cut"])
            .key("Cmd+X")
            .alias(&["cut"])
            .params("{handles?}")
            .interactive(|_| Ok(Box::new(SelectThen::new(ToClip { cut: true })))),
        CommandSpec::new("copyclip", "Copy", |s, p| copy(s, p, None))
            .menu(&["Edit", "Copy"])
            .key("Cmd+C")
            .params("{handles?}")
            .noundo()
            .interactive(|_| Ok(Box::new(SelectThen::new(ToClip { cut: false })))),
        CommandSpec::new("copybase", "Copy with Base Point", |s, p| {
            let base = point_req("copybase", p, "base")?;
            copy(s, p, Some(base))
        })
        .menu(&["Edit", "Copy with Base Point"])
        .key("Cmd+Shift+C")
        .params("{base: [x,y], handles?}")
        .noundo()
        .interactive(|_| Ok(Box::new(CopyBase::default()))),
        CommandSpec::new("pasteclip", "Paste", paste)
            .menu(&["Edit", "Paste"])
            .key("Cmd+V")
            .alias(&["paste"])
            .params("{at?: [x,y]} (default: where it was copied from)")
            .enabled(|s| {
                has_doc(s)?;
                if s.clipboard.is_some() { Ok(()) } else { Err(say("the clipboard is empty")) }
            })
            .interactive(|_| Ok(Box::new(Paste))),
    ]
}

fn upper(name: &str) -> String {
    name.to_ascii_uppercase()
}

/// Most shapes looked through for what they use.
const MOST_LOOKED_AT: usize = 5_000_000;

/// The shapes `of` in a drawing of their own, with what they use.
fn extract(d: &Drawing, of: &[Handle]) -> Drawing {
    let mut out = Drawing::new_metric();
    let (mut layers, mut linetypes, mut styles, mut blocks) = (HashSet::new(), HashSet::new(), HashSet::new(), HashSet::new());
    let mut note = |e: &Entity| {
        layers.insert(upper(&e.common.layer));
        linetypes.insert(upper(&e.common.linetype));
        match &e.kind {
            EntityKind::Text(t) | EntityKind::Paragraph(Paragraph { text: t, .. }) => {
                styles.insert(upper(&t.style));
                None
            }
            EntityKind::Insert(i) => Some(i.block.clone()),
            _ => None,
        }
    };
    let mut to_visit = Vec::new();
    for e in of.iter().filter_map(|h| d.entity(*h)) {
        if !out.model.contains(e.handle) {
            to_visit.extend(note(e));
            out.model.push(Entity::clone(e));
        }
    }
    let mut looked_at = 0;
    while let Some(name) = to_visit.pop() {
        if let Some(b) = d.block(&name).filter(|_| blocks.insert(upper(&name))) {
            to_visit.extend(b.entities.iter().take(MOST_LOOKED_AT.saturating_sub(looked_at)).filter_map(|e| note(e)));
            looked_at += b.entities.len();
        }
    }
    out.layers = d.layers.iter().filter(|l| layers.contains(&upper(&l.name))).cloned().collect::<Vec<_>>().into();
    linetypes.extend(out.layers.iter().map(|l| upper(&l.linetype)));
    out.linetypes = d.linetypes.iter().filter(|l| linetypes.contains(&upper(&l.name))).cloned().collect::<Vec<_>>().into();
    out.text_styles = d.text_styles.iter().filter(|t| styles.contains(&upper(&t.name))).cloned().collect::<Vec<_>>().into();
    for (name, b) in d.blocks.iter().filter(|(name, _)| blocks.contains(&upper(name))) {
        out.blocks.insert(name.clone(), b.clone());
    }
    out.groups = d.groups.iter().filter(|g| !g.members.is_empty() && g.members.iter().all(|h| out.model.contains(*h))).cloned().collect();
    out
}

/// Adds what `ours` has no name for.
fn add_missing<T: Clone>(ours: &mut NamedList<T>, theirs: &NamedList<T>, name: fn(&T) -> &str) {
    let mut have: HashSet<String> = ours.iter().map(|t| upper(name(t))).collect();
    for t in theirs.iter() {
        if have.insert(upper(name(t))) {
            ours.push(t.clone());
        }
    }
}

/// The blocks of `from` that `d` needs, and the name each gets there.
fn new_names(d: &Drawing, from: &Drawing) -> BTreeMap<String, String> {
    let mut taken: HashSet<String> = d.blocks.keys().map(|k| upper(k)).collect();
    // Numbers go on from the last one given out, so many blocks don't search the same numbers again.
    let mut last: HashMap<String, usize> = HashMap::new();
    let mut names = BTreeMap::new();
    for name in from.blocks.keys() {
        let mut to = name.clone();
        if taken.contains(&upper(name)) {
            if !name.starts_with('*') {
                continue;
            }
            let stem = name.trim_end_matches(|c: char| c.is_ascii_digit());
            let number = last.entry(upper(stem)).or_default();
            while taken.contains(&upper(&to)) {
                *number += 1;
                to = format!("{stem}{number}");
            }
        }
        taken.insert(upper(&to));
        names.insert(name.clone(), to);
    }
    names
}

/// A copy of `e` for `d`.
fn adopt(d: &mut Drawing, e: &Entity, names: &BTreeMap<String, String>) -> Entity {
    let mut e = Entity { handle: d.new_handle(), ..e.clone() };
    if let EntityKind::Insert(i) = &mut e.kind
        && let Some(name) = names.get(&i.block)
    {
        i.block.clone_from(name);
    }
    d.ensure_layer(&e.common.layer);
    e
}

/// Pastes the clipboard moved by `by`; the new shapes, now selected.
fn put(s: &mut Session, clip: &Clip, by: Vec2) -> Result<Vec<Handle>> {
    let owned = has_owner(s);
    let from = &clip.drawing;
    let d = s.doc_mut()?;
    add_missing(&mut d.layers, &from.layers, |l| &l.name);
    add_missing(&mut d.linetypes, &from.linetypes, |l| &l.name);
    add_missing(&mut d.text_styles, &from.text_styles, |t| &t.name);
    let names = new_names(d, from);
    for (name, to) in &names {
        let Some(b) = from.blocks.get(name) else { continue };
        let mut b = (**b).clone();
        b.name.clone_from(to);
        let shapes = std::mem::take(&mut b.entities);
        shapes.iter().for_each(|e| b.entities.push(adopt(d, e, &names)));
        d.blocks.insert(to.clone(), Shared::new(b));
    }
    let mut made = Vec::with_capacity(from.model.len());
    for source in from.model.iter() {
        let mut e = adopt(d, source, &names);
        e.kind.transform(&Mat3::translate(by));
        made.push((source.handle, e.handle));
        d.model.push(e);
    }
    if !owned {
        copy_groups(d, &from.groups, &made);
    }
    let serial = clip.serial;
    s.ext.note_copies(made.iter().map(|(handle, new)| (*new, Source::Clipboard { serial, handle: *handle })));
    let made: Vec<Handle> = made.into_iter().map(|(_, new)| new).collect();
    s.set_selection(made.clone());
    Ok(made)
}

/// Puts the shapes on the clipboard, each once; how many.
fn take(s: &mut Session, shapes: &[Handle], base: Option<Vec2>) -> Result<usize> {
    let uid = s.state()?.uid;
    let d = s.doc()?;
    let drawing = extract(d, shapes);
    let round = || drawing.model.iter().fold(Bounds2::EMPTY, |b, e| b.union(&entity_bounds(d, e, 0))).min;
    let base = base.unwrap_or_else(|| Some(round()).filter(|p| p.is_finite()).unwrap_or(Vec2::ZERO));
    let serial = s.clipboard.as_ref().map_or(1, |c| c.serial.wrapping_add(1));
    let handles = drawing.model.handles();
    let copied = handles.len();
    s.clipboard = (copied > 0).then(|| Shared::new(Clip { drawing, base, serial }));
    s.ext.note_clipboard(ClipboardCopy { serial, uid, handles });
    Ok(copied)
}

fn copy(s: &mut Session, p: &Value, base: Option<Vec2>) -> Result<Value> {
    let shapes = targets(s, p)?;
    Ok(json!({ "copied": take(s, &shapes, base)? }))
}

fn cut(s: &mut Session, p: &Value, base: Option<Vec2>) -> Result<Value> {
    let shapes = targets(s, p)?;
    let d = s.doc()?;
    let mut seen = HashSet::new();
    let there = shapes.into_iter().filter(|h| d.entity(*h).is_some() && seen.insert(*h));
    let (locked, free): (Vec<Handle>, Vec<Handle>) = there.partition(|h| is_locked(d, *h));
    let locked = match locked.len() {
        0 => None,
        1 => Some("1 object was on a locked layer.".to_owned()),
        n => Some(format!("{n} objects were on a locked layer.")),
    };
    if free.is_empty() {
        let nothing = "Nothing was cut.";
        return Ok(json!({ "cut": 0, "message": locked.map_or(nothing.to_owned(), |l| format!("{l} {nothing}")) }));
    }
    let mut answer = json!({ "cut": take(s, &free, base)? });
    let d = s.doc_mut()?;
    free.iter().for_each(|h| drop(d.remove_entity(*h)));
    s.set_selection(Vec::new());
    if let Some(message) = locked {
        answer["message"] = json!(message);
    }
    Ok(answer)
}

/// CUTCLIP and COPYCLIP: the shapes, unless some are selected.
struct ToClip {
    cut: bool,
}

impl Then for ToClip {
    fn name(&self) -> &'static str {
        if self.cut { "CUTCLIP" } else { "COPYCLIP" }
    }
    fn begin(&mut self, s: &mut Session, shapes: &[Handle]) -> Result<Step> {
        let which = json!({ "handles": hex(shapes) });
        let done = if self.cut { cut(s, &which, None)? } else { copy(s, &which, None)? };
        if let Some(message) = done.get("message").and_then(Value::as_str) {
            s.echo(message);
        }
        Ok(Step::Done)
    }
    fn prompt(&self, _s: &Session) -> Prompt {
        Prompt::new("", Accept::POINT)
    }
    fn input(&mut self, _s: &mut Session, _shapes: &[Handle], _i: Input) -> Result<Step> {
        Ok(Step::Done)
    }
}

fn paste(s: &mut Session, p: &Value) -> Result<Value> {
    let clip = s.clipboard.clone().ok_or_else(|| bad("pasteclip", "the clipboard is empty"))?;
    let by = point_param(p, "at").map_or(Vec2::ZERO, |at| at - clip.base);
    Ok(json!({ "handles": hex(&put(s, &clip, by)?) }))
}

/// PASTECLIP: where the base point goes.
struct Paste;

impl Interactive for Paste {
    fn name(&self) -> &'static str {
        "PASTECLIP"
    }
    fn begin(&mut self, s: &mut Session) -> Result<Step> {
        if s.clipboard.is_none() {
            s.echo("Clipboard is empty.");
            return Ok(Step::Done);
        }
        Ok(Step::Continue)
    }
    fn prompt(&self, _s: &Session) -> Prompt {
        Prompt::new("Specify insertion point", Accept::POINT)
    }
    fn input(&mut self, s: &mut Session, i: Input) -> Result<Step> {
        match (i, s.clipboard.clone()) {
            (Input::Point(p), Some(clip)) => {
                put(s, &clip, p - clip.base)?;
                Ok(Step::Done)
            }
            (Input::Enter, _) => Ok(Step::Done),
            _ => Ok(Step::Continue),
        }
    }
    fn drag(&self, s: &Session, c: Vec2) -> Option<Drag> {
        let clip = s.clipboard.as_ref()?;
        Some(Drag { handles: Vec::new(), matrix: Mat3::translate(c - clip.base), extra: Vec::new(), clipboard: true, joined: false, copies: true })
    }
    fn preview(&self, s: &Session, c: Vec2) -> Vec<EntityKind> {
        let Some(clip) = &s.clipboard else { return Vec::new() };
        let mut shapes: Vec<EntityKind> = clip.drawing.model.iter().take(MOST_SHOWN).map(|e| e.kind.clone()).collect();
        shapes.iter_mut().for_each(|k| k.transform(&Mat3::translate(c - clip.base)));
        shapes
    }
}

/// COPYBASE: the base point, then the shapes unless some are selected.
#[derive(Default)]
struct CopyBase {
    base: Option<Vec2>,
    select: SelectPhase,
}

impl Interactive for CopyBase {
    fn name(&self) -> &'static str {
        "COPYBASE"
    }
    fn begin(&mut self, s: &mut Session) -> Result<Step> {
        self.select = SelectPhase::begin(s);
        Ok(Step::Continue)
    }
    fn prompt(&self, _s: &Session) -> Prompt {
        if self.base.is_none() { Prompt::new("Specify base point", Accept::POINT) } else { self.select.prompt() }
    }
    fn input(&mut self, s: &mut Session, i: Input) -> Result<Step> {
        match (self.base, i) {
            (None, Input::Point(p)) => {
                self.base = Some(p);
                if self.select.done {
                    take(s, &self.select.picked, self.base)?;
                    return Ok(Step::Done);
                }
                Ok(Step::Continue)
            }
            (None, _) => Ok(Step::Continue),
            (_, i) => match self.select.feed(s, &i) {
                Selected::More => Ok(Step::Continue),
                Selected::Nothing => Ok(Step::Done),
                Selected::Done => {
                    take(s, &self.select.picked, self.base)?;
                    s.set_selection(Vec::new());
                    Ok(Step::Done)
                }
            },
        }
    }
}
