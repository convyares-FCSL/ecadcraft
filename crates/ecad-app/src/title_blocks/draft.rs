//! The title block editor's draft (like the symbol builder's): nothing is written while
//! editing; the draft has its own undo; drafts are kept in eframe storage under [`DRAFTS_KEY`]
//! (per project, at most [`MAX_DRAFTS`]) so a crash loses nothing. Save writes one transaction.

use std::collections::{BTreeMap, BTreeSet};

use ecad_engine::sketch::{From, Made, Piece};
use ecad_model::objects::title_block::{BlockItem, LayoutError, LineWeight, MAX_ITEMS, Rect, TitleBlockLayout};
use ecad_model::{Primitive, Pt};
use ecad_text_macros::tr;
use serde::{Deserialize, Serialize};

use crate::AppError;
use crate::sketch::Drawn;

/// The eframe storage key of the editor's drafts.
pub const DRAFTS_KEY: &str = "title_block_drafts";
/// Most drafts kept per project.
pub(crate) const MAX_DRAFTS: usize = 8;
/// Most undo steps kept.
pub(crate) const MAX_UNDO: usize = 200;
/// The snap step, mm.
pub(crate) const SNAP_MM: f64 = 1.0;
/// The step with snap off, mm.
pub(crate) const FREE_MM: f64 = 0.1;
/// The smallest side of a box, mm.
pub(crate) const MIN_SIDE_MM: f64 = 0.5;

/// What Save writes: the frame's name, fields and block.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct State {
    pub name: String,
    /// The frame's fields (`sheet`, `margins`, zones…), as `titleblock` returns them.
    pub fields: BTreeMap<String, String>,
    pub layout: TitleBlockLayout,
}

/// A draft of one frame.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Draft {
    /// The frame's ID (`sheet` or `#…`).
    pub id: String,
    pub builtin: bool,
    pub now: State,
    /// As last read from the project (Save and Discard compare with it).
    pub base: State,
    #[serde(skip)]
    pub undo: Vec<State>,
    #[serde(skip)]
    pub redo: Vec<State>,
    #[serde(skip)]
    pub selected: BTreeSet<usize>,
}

impl Draft {
    pub fn new(id: &str, builtin: bool, state: State) -> Draft {
        Draft { id: id.to_string(), builtin, now: state.clone(), base: state, undo: Vec::new(), redo: Vec::new(), selected: BTreeSet::new() }
    }

    /// Whether the draft differs from the project's frame.
    pub fn changed(&self) -> bool {
        self.now != self.base
    }

    /// Record the state before an edit (one undo step).
    pub fn step(&mut self) {
        self.undo.push(self.now.clone());
        if self.undo.len() > MAX_UNDO {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    pub fn undo(&mut self) -> bool {
        match self.undo.pop() {
            Some(s) => {
                self.redo.push(std::mem::replace(&mut self.now, s));
                self.selected.retain(|i| *i < self.now.layout.items.len());
                true
            }
            None => false,
        }
    }

    pub fn redo(&mut self) -> bool {
        match self.redo.pop() {
            Some(s) => {
                self.undo.push(std::mem::replace(&mut self.now, s));
                self.selected.retain(|i| *i < self.now.layout.items.len());
                true
            }
            None => false,
        }
    }

    /// Add `item` and select it alone; returns its index.
    pub fn add(&mut self, item: BlockItem) -> usize {
        self.step();
        self.now.layout.items.push(item);
        let i = self.now.layout.items.len() - 1;
        self.selected = BTreeSet::from([i]);
        i
    }

    /// The items outside the block (drawn with a warning outline), by index.
    pub fn outside(&self) -> Vec<usize> {
        let (w, h) = self.now.layout.size;
        self.now
            .layout
            .items
            .iter()
            .enumerate()
            .filter(|(_, i)| i.bounds().is_some_and(|b| b.x < -1e-6 || b.y < -1e-6 || b.right() > w + 1e-6 || b.top() > h + 1e-6))
            .map(|(n, _)| n)
            .collect()
    }
}

/// The outline of `item`, as the tools take hold of it: a line or a shape is itself, the rest a box.
pub(crate) fn piece(item: &BlockItem) -> Piece {
    let pt = |p: (f64, f64)| Pt::new(p.0, p.1);
    match item {
        BlockItem::Line { a, b, .. } => Piece::shape(Primitive::Line { a: pt(*a), b: pt(*b) }),
        BlockItem::Shape { shape, .. } => Piece::shape(shape.clone()),
        BlockItem::Text { at, .. } | BlockItem::Field { at, .. } | BlockItem::RevTable { at, .. } | BlockItem::Logo { at, .. } => {
            Piece::boxed(Pt::new(at.x, at.y), Pt::new(at.right(), at.top()))
        }
    }
}

/// `item` with the outline `shape`.
fn shaped(item: &BlockItem, shape: Primitive, weight: LineWeight) -> BlockItem {
    let mut now = item.clone();
    match &mut now {
        BlockItem::Line { .. } | BlockItem::Shape { .. } => return drawn(shape, weight),
        BlockItem::Text { at, .. } | BlockItem::Field { at, .. } | BlockItem::RevTable { at, .. } | BlockItem::Logo { at, .. } => {
            if let Some((lo, hi)) = ecad_model::geometry::geom::extents(std::slice::from_ref(&shape)) {
                *at = Rect::new(lo.x, lo.y, (hi.x - lo.x).max(MIN_SIDE_MM), (hi.y - lo.y).max(MIN_SIDE_MM));
            }
        }
    }
    now
}

/// What is drawn: a line is an item of its own kind.
fn drawn(shape: Primitive, weight: LineWeight) -> BlockItem {
    match shape {
        Primitive::Line { a, b } => BlockItem::Line { a: (a.x, a.y), b: (b.x, b.y), weight },
        shape => BlockItem::Shape { shape, weight },
    }
}

fn weight(item: &BlockItem) -> Option<LineWeight> {
    match item {
        BlockItem::Line { weight, .. } | BlockItem::Shape { weight, .. } => Some(*weight),
        _ => None,
    }
}

/// Move `item` by (dx, dy) mm.
pub(crate) fn move_item(item: &mut BlockItem, dx: f64, dy: f64) {
    *item = shaped(item, piece(item).moved(Pt::new(dx, dy)), weight(item).unwrap_or_default());
}

impl Drawn for Draft {
    fn pieces(&self) -> Vec<Piece> {
        self.now.layout.items.iter().map(piece).collect()
    }

    fn put(&mut self, made: Vec<Made>) -> Result<Vec<usize>, AppError> {
        let was = &self.now.layout.items;
        if made.len() > MAX_ITEMS {
            return Err(AppError::refused(LayoutError::TooManyItems(made.len()).to_string()));
        }
        let changed = |m: &Made| if let From::Kept(i) = m.from { was.get(i).filter(|item| piece(item).shape != m.shape) } else { None };
        // A corner's arc is as thick as its sides.
        let of_new = made.iter().filter_map(changed).find_map(weight).unwrap_or_default();
        let items: Vec<BlockItem> = made
            .into_iter()
            .map(|m| match (m.from, m.shape) {
                (From::Kept(i) | From::Copy(i), shape) => match was.get(i) {
                    Some(item) if piece(item).shape == shape => item.clone(),
                    Some(item) => shaped(item, shape, weight(item).unwrap_or_default()),
                    None => drawn(shape, of_new),
                },
                (From::New, shape) => drawn(shape, of_new),
            })
            .collect();
        self.step();
        self.now.layout.items = items;
        Ok((0..self.now.layout.items.len()).collect())
    }

    /// A line or a shape gives its thickness; a text or a field gives how its text is drawn.
    fn give_look(&mut self, from: usize, to: usize) -> Result<(), AppError> {
        let items = &self.now.layout.items;
        let (Some(from), Some(mut now)) = (items.get(from), items.get(to).cloned()) else { return Ok(()) };
        match (from, &mut now) {
            (
                BlockItem::Line { weight: given, .. } | BlockItem::Shape { weight: given, .. },
                BlockItem::Line { weight, .. } | BlockItem::Shape { weight, .. },
            ) => *weight = *given,
            (
                BlockItem::Text { draw: given, .. } | BlockItem::Field { draw: given, .. },
                BlockItem::Text { draw, .. } | BlockItem::Field { draw, .. },
            ) => *draw = given.clone(),
            _ => return Err(AppError::refused(tr!("sketch.match_two_alike"))),
        }
        if items.get(to) != Some(&now) {
            self.step();
            if let Some(item) = self.now.layout.items.get_mut(to) {
                *item = now;
            }
        }
        Ok(())
    }

    fn selected(&mut self) -> &mut BTreeSet<usize> {
        &mut self.selected
    }

    fn undo(&mut self) -> bool {
        Draft::undo(self)
    }

    fn redo(&mut self) -> bool {
        Draft::redo(self)
    }
}

/// `v` on the snap grid.
pub fn snap(v: f64, on: bool) -> f64 {
    let step = if on { SNAP_MM } else { FREE_MM };
    ((v / step).round() * step * 1e9).round() / 1e9
}

/// The drafts of every project, by project key.
#[derive(Debug, Default)]
pub struct Drafts {
    by_project: BTreeMap<String, Vec<Draft>>,
}

impl Drafts {
    /// Read the stored drafts; anything unreadable is dropped.
    pub fn from_stored(text: Option<&str>) -> Drafts {
        let by_project: BTreeMap<String, Vec<Draft>> = text.and_then(|t| serde_json::from_str(t).ok()).unwrap_or_default();
        Drafts { by_project }
    }

    pub fn to_stored(&self) -> String {
        serde_json::to_string(&self.by_project).unwrap_or_default()
    }

    /// Keep `d` for project `key` (only changed drafts are kept; the oldest go past the bound).
    pub fn keep(&mut self, key: &str, d: &Draft) {
        let v = self.by_project.entry(key.to_string()).or_default();
        v.retain(|x| x.id != d.id);
        if d.changed() {
            v.push(d.clone());
        }
        while v.len() > MAX_DRAFTS {
            v.remove(0);
        }
    }

    /// The kept draft of frame `id` in project `key`.
    pub fn get(&self, key: &str, id: &str) -> Option<&Draft> {
        self.by_project.get(key)?.iter().find(|d| d.id == id)
    }

    /// Whether project `key` keeps a changed draft of frame `id` (the list's dot).
    pub fn has(&self, key: &str, id: &str) -> bool {
        self.get(key, id).is_some()
    }

    pub fn forget(&mut self, key: &str, id: &str) {
        if let Some(v) = self.by_project.get_mut(key) {
            v.retain(|x| x.id != id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state() -> State {
        State { name: "A3".into(), fields: BTreeMap::new(), layout: TitleBlockLayout::blank(180.0, 40.0) }
    }

    #[test]
    fn undo_redo_and_changed() {
        let mut d = Draft::new("#1", false, state());
        assert!(!d.changed());
        d.add(BlockItem::Line { a: (0.0, 0.0), b: (10.0, 0.0), weight: LineWeight::Thin });
        assert!(d.changed());
        let moved = Made { from: From::Kept(0), shape: d.pieces()[0].moved(Pt::new(1.0, 0.0)) };
        assert_eq!(d.put(vec![moved]).unwrap(), [0]);
        assert!(matches!(d.now.layout.items[0], BlockItem::Line { a: (1.0, 0.0), .. }));
        assert!(d.undo());
        assert!(d.undo());
        assert!(!d.changed());
        assert!(d.redo());
        assert_eq!(d.now.layout.items.len(), 1);
    }

    #[test]
    fn drafts_store_and_bound() {
        let mut all = Drafts::default();
        for i in 0..12 {
            let mut d = Draft::new(&format!("#{i}"), false, state());
            d.now.name = "changed".into();
            all.keep("p", &d);
        }
        let back = Drafts::from_stored(Some(&all.to_stored()));
        assert!(back.has("p", "#11") && !back.has("p", "#0"));
        assert_eq!(Drafts::from_stored(Some("{not json")).to_stored(), "{}");
    }
}
