//! The title block editor's draft (like the symbol builder's): nothing is written while
//! editing; the draft has its own undo; drafts are kept in eframe storage under [`DRAFTS_KEY`]
//! (per project, at most [`MAX_DRAFTS`]) so a crash loses nothing. Save writes one transaction.

use std::collections::{BTreeMap, BTreeSet};

use ecad_engine::sketch::{From, Made, Piece};
use ecad_model::objects::title_block::{BlockItem, Fitted, LayoutError, LineWeight, MAX_ITEMS, Rect, TitleBlockLayout};
use ecad_model::{Primitive, Pt};
use ecad_text_macros::tr;
use serde::{Deserialize, Serialize};

use crate::AppError;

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
    /// What is selected, by its place in the arrangement that is shown.
    #[serde(skip)]
    pub selected: BTreeSet<usize>,
    /// Whether the arrangement for narrow sheets is shown, and changed.
    #[serde(skip)]
    pub narrow: bool,
}

impl Draft {
    pub fn new(id: &str, builtin: bool, state: State) -> Draft {
        let (undo, redo, selected) = (Vec::new(), Vec::new(), BTreeSet::new());
        Draft { id: id.to_string(), builtin, now: state.clone(), base: state, undo, redo, selected, narrow: false }
    }

    /// The arrangement that is shown.
    pub fn block(&self) -> &TitleBlockLayout {
        self.now.layout.of(self.narrow)
    }

    /// [`Self::block`], to change it.
    pub fn block_mut(&mut self) -> &mut TitleBlockLayout {
        self.now.layout.of_mut(self.narrow)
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
                let items = self.block().items.len();
                self.selected.retain(|i| *i < items);
                true
            }
            None => false,
        }
    }

    pub fn redo(&mut self) -> bool {
        match self.redo.pop() {
            Some(s) => {
                self.undo.push(std::mem::replace(&mut self.now, s));
                let items = self.block().items.len();
                self.selected.retain(|i| *i < items);
                true
            }
            None => false,
        }
    }

    /// Add `item` and select it alone; returns its index.
    pub fn add(&mut self, item: BlockItem) -> usize {
        self.step();
        let items = &mut self.block_mut().items;
        items.push(item);
        let i = items.len() - 1;
        self.selected = BTreeSet::from([i]);
        i
    }

    /// Take what the tools made as the items on the sheet, in one undo step: `fitted` is how they stood there. What the sheet has no room for
    /// stays, in its place. Where each of `made` now is in the block.
    ///
    /// # Errors
    /// There are more than a block holds; nothing has changed.
    pub(crate) fn take(&mut self, made: Vec<Made>, fitted: &Fitted) -> Result<Vec<usize>, AppError> {
        let was = &self.block().items;
        let out: Vec<usize> = (0..was.len()).filter(|i| fitted.place_of(*i).is_none()).collect();
        if made.len() + out.len() > MAX_ITEMS {
            return Err(AppError::refused(LayoutError::TooManyItems(made.len() + out.len()).to_string()));
        }
        // Each with its place in the block, and its outline on the sheet.
        let of = |i: usize| {
            let stored = *fitted.from.get(i)?;
            Some((stored, was.get(stored)?, piece(fitted.layout.items.get(i)?).shape))
        };
        let changed = |m: &Made| if let From::Kept(i) = m.from { of(i).filter(|(_, _, shape)| *shape != m.shape) } else { None };
        // A corner's arc is as thick as its sides.
        let of_new = made.iter().filter_map(changed).find_map(|(_, item, _)| weight(item)).unwrap_or_default();
        let mut out = out.into_iter().peekable();
        let (mut items, mut places) = (Vec::with_capacity(was.len()), Vec::with_capacity(made.len()));
        for m in made {
            let (From::Kept(i) | From::Copy(i)) = m.from else {
                places.push(items.len());
                items.push(fitted.stored(drawn(m.shape, of_new), None));
                continue;
            };
            let Some((stored, item, shape)) = of(i) else { continue };
            if matches!(m.from, From::Kept(_)) {
                while let Some(left) = out.next_if(|o| *o < stored) {
                    items.extend(was.get(left).cloned());
                }
            }
            places.push(items.len());
            let same = shape == m.shape;
            items.push(if same { item.clone() } else { fitted.stored(shaped(item, m.shape, weight(item).unwrap_or_default()), Some(item)) });
        }
        items.extend(out.filter_map(|left| was.get(left).cloned()));
        self.step();
        self.block_mut().items = items;
        Ok(places)
    }

    /// Item `i` put where `item`, which has its looks, stands on the sheet: no undo step of its own.
    pub(crate) fn put(&mut self, i: usize, item: BlockItem, fitted: &Fitted) {
        if let Some(was) = self.block_mut().items.get_mut(i) {
            *was = fitted.stored(item, Some(was));
        }
    }

    /// Give item `to` the look of item `from`, in one undo step: a line or a shape its thickness; a text or a field how its text is drawn.
    ///
    /// # Errors
    /// The two have different ones.
    pub(crate) fn give_look(&mut self, from: usize, to: usize) -> Result<(), AppError> {
        let items = &self.block().items;
        let (Some(from), Some(mut now)) = (items.get(from), items.get(to).cloned()) else { return Ok(()) };
        match (from, &mut now) {
            (
                BlockItem::Line { weight: given, .. } | BlockItem::Shape { weight: given, .. },
                BlockItem::Line { weight, .. } | BlockItem::Shape { weight, .. },
            ) => *weight = *given,
            (
                BlockItem::Text { draw: given, .. } | BlockItem::Field { draw: given, .. },
                BlockItem::Text { draw, .. } | BlockItem::Field { draw, .. },
            ) => *draw = *given,
            _ => return Err(AppError::refused(tr!("sketch.match_two_alike"))),
        }
        if items.get(to) != Some(&now) {
            self.step();
            if let Some(item) = self.block_mut().items.get_mut(to) {
                *item = now;
            }
        }
        Ok(())
    }
}

/// The items of `l` outside its block (drawn with a warning outline), by index.
pub(crate) fn outside(l: &TitleBlockLayout) -> Vec<usize> {
    let (w, h) = l.size;
    let out = |b: Rect| b.x < -1e-6 || b.y < -1e-6 || b.right() > w + 1e-6 || b.top() > h + 1e-6;
    l.items.iter().enumerate().filter(|(_, i)| i.bounds().is_some_and(out)).map(|(n, _)| n).collect()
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

/// `item`, with its looks, where `there` is.
pub(crate) fn placed(item: &BlockItem, there: &BlockItem) -> BlockItem {
    shaped(item, piece(there).shape, weight(item).unwrap_or_default())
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

/// `item` moved by (dx, dy) mm.
pub(crate) fn moved(item: &BlockItem, dx: f64, dy: f64) -> BlockItem {
    shaped(item, piece(item).moved(Pt::new(dx, dy)), weight(item).unwrap_or_default())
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
        let moved = Made { from: From::Kept(0), shape: piece(&d.now.layout.items[0]).moved(Pt::new(1.0, 0.0)) };
        let on = crate::title_blocks::on_sheet::Lay::default().fitted(&d.now.layout);
        assert_eq!(d.take(vec![moved], &on).unwrap(), [0]);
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
