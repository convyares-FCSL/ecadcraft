// Adapted from CADCraft, Copyright (c) 2026 ArtCraft Team and the CADCraft contributors, MIT OR Apache-2.0.
//! "Select objects", then something done with them: the part every editing command shares.

use super::select::{SelectPhase, Selected, is_locked, say_if_all_locked};
use crate::own::doc::{Drawing, Entity, EntityKind, Group, Handle, Line};
use crate::own::geom::{Mat3, Vec2};
use crate::own::session::{Drag, Input, Interactive, Prompt, Result, Session, Source, Step};

/// What a command does with the shapes once they are known.
pub(super) trait Then: Send {
    fn name(&self) -> &'static str;
    /// What it says before it asks for shapes, when it always asks for them.
    fn asks(&self) -> Option<&'static str> {
        None
    }
    /// An answer at "Select objects" took `shapes` to what is picked, or away from it.
    fn picks(&mut self, _s: &mut Session, _shapes: &[Handle], _removing: bool) {}
    /// A word given while objects are still asked for, such as which way to mirror them. Whether it is one of its own.
    fn told(&mut self, _word: &str) -> bool {
        false
    }
    /// Those of the shapes the command works on.
    fn sift(&self, _s: &Session, shapes: Vec<Handle>) -> Result<Vec<Handle>> {
        Ok(shapes)
    }
    /// Whether what is joined to the shapes is drawn again as they follow the cursor ([`Drag::joined`]).
    fn joined(&self) -> bool {
        false
    }
    /// Whether the shapes stay where they are too ([`Drag::copies`]).
    fn copies(&self) -> bool {
        false
    }
    /// The shapes are known. A command that needs no more does its work here.
    fn begin(&mut self, _s: &mut Session, _shapes: &[Handle]) -> Result<Step> {
        Ok(Step::Continue)
    }
    fn prompt(&self, s: &Session) -> Prompt;
    fn input(&mut self, s: &mut Session, shapes: &[Handle], i: Input) -> Result<Step>;
    /// How the shapes follow the cursor.
    fn follow(&self, _s: &Session, _cursor: Vec2) -> Option<Follow> {
        None
    }
    /// What is drawn when they don't.
    fn band(&self, _s: &Session, _shapes: &[Handle], _cursor: Vec2) -> Vec<EntityKind> {
        Vec::new()
    }
}

/// The shapes as they would be at the cursor, and the rubber band.
pub(super) struct Follow {
    pub(super) matrix: Mat3,
    pub(super) band: Option<(Vec2, Vec2)>,
}

pub(super) fn line(a: Vec2, b: Vec2) -> EntityKind {
    EntityKind::Line(Line { a: a.to3(0.0), b: b.to3(0.0) })
}

/// Asks for shapes unless some are selected, then does `T` with them.
pub(super) struct SelectThen<T> {
    select: SelectPhase,
    then: T,
}

impl<T> SelectThen<T> {
    pub(super) fn new(then: T) -> Self {
        SelectThen { select: SelectPhase::default(), then }
    }
}

impl<T: Then> SelectThen<T> {
    fn start(&mut self, s: &mut Session) -> Result<Step> {
        self.select.picked = self.then.sift(s, std::mem::take(&mut self.select.picked))?;
        self.then.begin(s, &self.select.picked)
    }
}

/// Most shapes drawn one by one while they follow the cursor.
pub(super) const MOST_SHOWN: usize = 500;
/// Most texts drawn one by one while shapes are mirrored; the rest follow under the transform.
const MOST_TEXTS: usize = 1000;

impl<T: Then> Interactive for SelectThen<T> {
    fn name(&self) -> &'static str {
        self.then.name()
    }
    fn begin(&mut self, s: &mut Session) -> Result<Step> {
        if let Some(text) = self.then.asks() {
            s.set_selection(Vec::new());
            s.echo(text);
        }
        self.select = SelectPhase::begin(s);
        if self.select.done { self.start(s) } else { Ok(Step::Continue) }
    }
    fn prompt(&self, s: &Session) -> Prompt {
        if self.select.done { self.then.prompt(s) } else { self.select.prompt() }
    }
    fn input(&mut self, s: &mut Session, i: Input) -> Result<Step> {
        if self.select.done {
            return self.then.input(s, &self.select.picked, i);
        }
        if let Input::Keyword(word) = &i
            && self.then.told(word)
        {
            return Ok(Step::Continue);
        }
        if let Input::Pick(shapes) = &i {
            self.then.picks(s, shapes, self.select.removing);
        }
        match self.select.feed(s, &i) {
            Selected::More => Ok(Step::Continue),
            Selected::Nothing => Ok(Step::Done),
            Selected::Done => self.start(s),
        }
    }
    fn preview(&self, s: &Session, c: Vec2) -> Vec<EntityKind> {
        if !self.select.done {
            return Vec::new();
        }
        let (Some(f), Ok(d)) = (self.then.follow(s, c), s.doc()) else { return self.then.band(s, &self.select.picked, c) };
        let shown = self.select.picked.iter().take(MOST_SHOWN).filter_map(|h| d.entity(*h));
        let mut out: Vec<EntityKind> = shown.map(|e| moved(&e.kind, &f.matrix)).collect();
        out.extend(f.band.map(|(a, b)| line(a, b)));
        out
    }
    fn drag(&self, s: &Session, c: Vec2) -> Option<Drag> {
        let Follow { matrix, band } = self.then.follow(s, c).filter(|_| self.select.done)?;
        let mut extra: Vec<EntityKind> = band.map(|(a, b)| line(a, b)).into_iter().collect();
        let mut handles = self.select.picked.clone();
        // A mirrored text stays readable, which no transform of its picture gives.
        if matrix.is_mirroring() {
            let d = s.doc().ok()?;
            let mut texts = Vec::new();
            handles.retain(|h| match d.entity(*h).map(|e| &e.kind) {
                Some(EntityKind::Text(_) | EntityKind::Paragraph(_)) if texts.len() < MOST_TEXTS => {
                    texts.push(*h);
                    false
                }
                _ => true,
            });
            extra.extend(texts.iter().filter_map(|h| d.entity(*h)).map(|e| moved(&e.kind, &matrix)));
        }
        Some(Drag { handles, matrix, extra, clipboard: false, joined: self.then.joined(), copies: self.then.copies() })
    }
}

pub(super) fn moved(k: &EntityKind, m: &Mat3) -> EntityKind {
    let mut k = k.clone();
    k.transform(m);
    k
}

/// The command is done with its shapes: they don't stay selected.
pub(super) fn finished(s: &mut Session) -> Result<Step> {
    s.set_selection(Vec::new());
    Ok(Step::Done)
}

/// Transforms the shapes, or copies of them, and gives the ones it changed or made. A shape on a locked layer can only be
/// copied; when that leaves nothing to change, it is said.
pub(super) fn transform(s: &mut Session, shapes: &[Handle], m: &Mat3, copy: bool) -> Result<Vec<Handle>> {
    if !copy {
        say_if_all_locked(s, shapes)?;
        let d = s.doc_mut()?;
        let free: Vec<Handle> = shapes.iter().copied().filter(|h| d.entity(*h).is_some() && !is_locked(d, *h)).collect();
        free.iter().try_for_each(|h| d.modify_entity(*h, |e| e.kind.transform(m)))?;
        return Ok(free);
    }
    let owned = has_owner(s);
    let d = s.doc_mut()?;
    let mut made = Vec::with_capacity(shapes.len());
    for h in shapes {
        let Some(e) = d.entity(*h).cloned() else { continue };
        let handle = d.new_handle();
        d.model.push(Entity { handle, common: e.common.clone(), kind: moved(&e.kind, m) });
        made.push((*h, handle));
    }
    if !owned {
        let groups = d.groups.clone();
        copy_groups(d, &groups, &made);
    }
    s.ext.note_copies(made.iter().map(|(from, new)| (*new, Source::Entity(*from))));
    Ok(made.into_iter().map(|(_, new)| new).collect())
}

/// Whether the drawing in front has an owner, who then keeps its groups.
pub(super) fn has_owner(s: &Session) -> bool {
    s.state().is_ok_and(|st| s.ext.owner_of(st.uid).is_some())
}

/// Most groups a drawing gets by copying.
const MAX_GROUPS: usize = 100_000;

/// Makes a group of the copies of each group in `groups` whose shapes were all copied; `made` is what was copied to what.
pub(super) fn copy_groups(d: &mut Drawing, groups: &[Group], made: &[(Handle, Handle)]) {
    let to: std::collections::HashMap<Handle, Handle> = made.iter().copied().collect();
    let mut taken: std::collections::HashSet<String> = d.groups.iter().map(|g| g.name.to_ascii_uppercase()).collect();
    let mut number = 1usize;
    for g in groups {
        let there: Vec<Handle> = g.members.iter().copied().filter(|h| d.entity(*h).is_some() || to.contains_key(h)).collect();
        let members: Vec<Handle> = there.iter().filter_map(|h| to.get(h).copied()).collect();
        if members.is_empty() || members.len() < there.len() || d.groups.len() >= MAX_GROUPS {
            continue;
        }
        while !taken.insert(format!("*A{number}")) {
            number += 1;
        }
        d.groups.push(Group { name: format!("*A{number}"), description: g.description.clone(), selectable: g.selectable, members });
    }
}
