// Adapted from CADCraft, Copyright (c) 2026 ArtCraft Team and the CADCraft contributors, MIT OR Apache-2.0.
//! Selecting: by clicks with no command running, and at a command's "Select objects".
//!
//! # Semantics
//! - A click on a shape selects it, and the groups it is in; a click beside one starts a window, and the next click ends it.
//!   Dragged to the left the window also takes what it touches.
//! - At "Select objects" the words `W`, `C`, `BOX`, `F`, `WP`, `CP` and `G` ask for a window, a crossing window, either, a
//!   fence, a polygon, a crossing polygon and a group; `ALL`, `L` and `P` take everything, the last shape drawn and what the
//!   last command worked on; `SI` ends the prompt after one selection.
//! - Shapes left out ([`Session::left_out`]) are never taken: a click goes through them to what lies beneath.

use std::collections::HashSet;

use serde::Serialize;

use super::prompt::{Accept, Input, Prompt};
use super::{Result, Session};
use crate::own::doc::{Drawing, Handle};
use crate::own::geom::{Bounds2, Vec2, point_in_polygon};
use crate::own::pick;

/// A selection window with one corner given.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct PendingWindow {
    pub corner: Vec2,
    pub during_command: bool,
}

/// What a window or a polygon went round.
#[derive(Clone, Debug, PartialEq)]
pub enum Area {
    Box(Bounds2),
    Polygon(Vec<Vec2>),
}

impl Area {
    pub fn contains(&self, p: Vec2) -> bool {
        match self {
            Area::Box(b) => b.contains(p),
            Area::Polygon(corners) => point_in_polygon(corners, p),
        }
    }
}

/// A way to select that is asked for by its name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelectKind {
    Window,
    Crossing,
    /// A window; dragged to the left, a crossing one.
    Box,
    Fence,
    Polygon,
    CrossingPolygon,
    Group,
}

/// Most corners a fence or polygon takes.
const MAX_CORNERS: usize = 10_000;

/// A way to select, and the points given so far.
#[derive(Clone, Debug, PartialEq)]
pub struct SelectMode {
    pub kind: SelectKind,
    pub points: Vec<Vec2>,
}

impl SelectMode {
    /// The way `word` asks for.
    pub fn from_word(word: &str) -> Option<Self> {
        let kind = match word.to_ascii_lowercase().as_str() {
            "w" | "window" => SelectKind::Window,
            "c" | "crossing" => SelectKind::Crossing,
            "box" => SelectKind::Box,
            "f" | "fence" => SelectKind::Fence,
            "wp" | "wpolygon" => SelectKind::Polygon,
            "cp" | "cpolygon" => SelectKind::CrossingPolygon,
            "g" | "group" => SelectKind::Group,
            _ => return None,
        };
        Some(SelectMode { kind, points: Vec::new() })
    }

    fn two_corners(&self) -> bool {
        matches!(self.kind, SelectKind::Window | SelectKind::Crossing | SelectKind::Box)
    }

    /// What it asks for next.
    pub fn prompt(&self) -> Prompt {
        let (first, next) = match self.kind {
            SelectKind::Group => return Prompt::new("Enter group name", Accept::TEXT),
            SelectKind::Window | SelectKind::Crossing | SelectKind::Box => ("Specify first corner", "Specify opposite corner"),
            SelectKind::Fence => ("Specify first fence point", "Specify next fence point"),
            SelectKind::Polygon | SelectKind::CrossingPolygon => ("Specify first polygon point", "Specify endpoint of line"),
        };
        match self.points.last() {
            None => Prompt::new(first, Accept::POINT),
            Some(p) if self.two_corners() => Prompt::new(next, Accept::POINT).corner(*p),
            Some(p) => Prompt::new(next, Accept::POINT).kw(&["Undo"]).base(*p),
        }
    }

    /// What it goes round; a fence goes round nothing.
    fn area(&self) -> Option<Area> {
        match (self.points.as_slice(), self.two_corners(), self.kind) {
            ([a, b, ..], true, _) => Some(Area::Box(Bounds2::new(*a, *b))),
            (p, _, SelectKind::Polygon | SelectKind::CrossingPolygon) if p.len() > 2 => Some(Area::Polygon(p.to_vec())),
            _ => None,
        }
    }

    /// The shapes it takes; `None` while it has too few points.
    pub fn select(&self, d: &Drawing) -> Option<Vec<Handle>> {
        let p = self.points.as_slice();
        match (self.kind, p) {
            (SelectKind::Window, [a, b, ..]) => Some(pick::select_window(d, Bounds2::new(*a, *b), false)),
            (SelectKind::Crossing, [a, b, ..]) => Some(pick::select_window(d, Bounds2::new(*a, *b), true)),
            (SelectKind::Box, [a, b, ..]) => Some(pick::select_window(d, Bounds2::new(*a, *b), b.x < a.x)),
            (SelectKind::Fence, [_, _, ..]) => Some(pick::select_fence(d, p)),
            (SelectKind::Polygon, [_, _, _, ..]) => Some(pick::select_polygon(d, p, false)),
            (SelectKind::CrossingPolygon, [_, _, _, ..]) => Some(pick::select_polygon(d, p, true)),
            _ => None,
        }
    }
}

impl Session {
    /// How far from a click a shape is still picked, on the page.
    pub(in crate::own) fn reach(&self) -> f64 {
        self.pixel_size() * self.settings.pickbox.max(1.0) * 1.5
    }

    /// The shape a selecting click at `p` takes.
    pub(crate) fn shape_at(&self, p: Vec2, reach: f64) -> Result<Option<Handle>> {
        let d = self.doc()?;
        if self.left_out.is_empty() {
            return Ok(pick::pick(d, p, reach));
        }
        Ok(pick::pick_all(d, p, reach).into_iter().find(|h| !self.left_out.contains(h)))
    }

    /// `picked` without what is left out, and after them the other shapes of their groups.
    fn with_groups(&self, mut picked: Vec<Handle>) -> Vec<Handle> {
        picked.retain(|h| !self.left_out.contains(h));
        let Ok(d) = self.doc() else { return picked };
        if !self.settings.pickgroups || !d.groups.iter().any(|g| g.selectable) {
            return picked;
        }
        let mut seen: HashSet<Handle> = picked.iter().copied().collect();
        let direct = seen.clone();
        let mut out = picked;
        for g in d.groups.iter().filter(|g| g.selectable && g.members.iter().any(|h| direct.contains(h))) {
            let shown = |h: &Handle| !self.left_out.contains(h) && d.model.get(*h).is_some_and(|e| d.is_visible(e));
            out.extend(g.members.iter().copied().filter(|h| shown(h) && seen.insert(*h)));
        }
        out
    }

    /// What a click at `p` takes: the shape there, or the shapes of the window it closes. Beside a shape it opens a window.
    fn click(&mut self, p: Vec2) -> Result<Option<(Vec<Handle>, bool)>> {
        if let Some(w) = self.pending_window.take() {
            let window = Bounds2::new(w.corner, p);
            self.selected_area = Some(Area::Box(window));
            let took = pick::select_window(self.doc()?, window, p.x < w.corner.x);
            return Ok(Some((self.with_groups(took), true)));
        }
        let picked = self.shape_at(p, self.reach())?;
        if picked.is_none() {
            self.pending_window = Some(PendingWindow { corner: p, during_command: self.running.is_some() });
        }
        Ok(picked.map(|h| (self.with_groups(vec![h]), false)))
    }

    /// A click with no command running.
    pub fn idle_click(&mut self, p: Vec2, shift: bool) -> Result<()> {
        let Some((took, window)) = self.click(p)? else { return Ok(()) };
        let add = self.settings.pickadd;
        let mut selection = if add || shift { self.selection() } else { Vec::new() };
        let had = took.first().is_some_and(|h| selection.contains(h));
        if shift && (add || (had && !window)) {
            selection.retain(|h| !took.contains(h));
        } else {
            selection.extend(took);
        }
        self.set_selection(selection);
        Ok(())
    }

    /// Opens a selection window by pressing and dragging, which works over a shape too. `false`: nothing is being selected.
    pub fn begin_window(&mut self, corner: Vec2) -> bool {
        let selecting = self.running.is_none() || self.current_prompt().is_some_and(|p| p.accept.select);
        let opens = self.settings.pickdrag && corner.is_finite() && selecting;
        if opens {
            self.pending_window = Some(PendingWindow { corner, during_command: self.running.is_some() });
        }
        opens
    }

    /// Whether a click now picks the shape under it.
    pub fn click_picks(&self) -> bool {
        self.pending_window.is_none() && self.select_mode.is_none() && self.current_prompt().is_none_or(|p| p.accept.select)
    }

    /// The shapes a click at `p` could mean, topmost first.
    pub fn pick_candidates(&self, p: Vec2) -> Vec<Handle> {
        match self.doc() {
            Ok(d) if self.click_picks() => pick::pick_all(d, p, self.reach()).into_iter().filter(|h| !self.left_out.contains(h)).collect(),
            _ => Vec::new(),
        }
    }

    /// The shape a prompt that picks one finds at `p`.
    pub fn pick_object(&self, p: Vec2, aperture: f64) -> Result<Option<Handle>> {
        let named = self.pick_hint.filter(|(_, at)| *at == p).map(|(h, _)| h);
        Ok(named.or(pick::pick(self.doc()?, p, aperture)))
    }

    /// Answers with a shape by its handle. A prompt that picks one with a point gets `at`, or a point of the shape, and finds
    /// this shape there whatever lies over it.
    pub fn input_object(&mut self, h: Handle, at: Option<Vec2>) -> Result<()> {
        let one = self.current_prompt().is_some_and(|p| p.accept.point && !p.accept.select && p.picks_objects());
        let own = || self.doc().ok()?.entity(h)?.kind.grips().first().copied();
        let Some(p) = at.or_else(own).filter(|p| one && p.is_finite()) else { return self.input(Input::Pick(vec![h])) };
        self.pick_hint = Some((h, p));
        let done = self.input(Input::Point(p));
        self.pick_hint = None;
        done
    }

    /// A way to select never outlives its command.
    pub(super) fn end_selecting(&mut self) {
        self.pending_window = None;
        self.select_mode = None;
        self.select_single = false;
    }

    /// An answer at "Select objects": the shapes it means, or itself when it means none. `None`: more is needed first.
    pub(super) fn selecting(&mut self, prompt: &Prompt, input: Input) -> Result<Option<Input>> {
        self.selected_area = None;
        if let Some(mode) = self.select_mode.take() {
            return self.continue_mode(mode, input);
        }
        let word = match &input {
            Input::Point(p) => {
                let took = self.click(*p)?;
                return Ok(took.map(|(shapes, _)| Input::Pick(shapes)));
            }
            Input::Text(t) | Input::Keyword(t) => t.trim().trim_start_matches('_').to_ascii_lowercase(),
            _ => return Ok(Some(input)),
        };
        let store = &self.doc()?.model;
        let shown = |h: &Handle| store.get(*h).is_some_and(|e| self.doc().is_ok_and(|d| d.is_visible(e)));
        let took: Vec<Handle> = match word.as_str() {
            "all" => store.handles().into_iter().filter(shown).collect(),
            "l" | "last" => store.iter_rev().map(|e| e.handle).find(shown).into_iter().collect(),
            "p" | "previous" => self.state()?.previous_selection.iter().copied().filter(shown).collect(),
            // Not a word for shapes: one of the command's own options comes first, then a way to select.
            word if matches!(input, Input::Keyword(_)) || prompt.keywords.iter().any(|k| k.eq_ignore_ascii_case(word)) => return Ok(Some(input)),
            word => {
                if let Some(mode) = SelectMode::from_word(word) {
                    self.pending_window = None;
                    self.select_mode = Some(mode);
                } else if matches!(word, "si" | "single") {
                    self.select_single = true;
                } else if !matches!(word, "au" | "auto" | "m" | "multiple") {
                    return Ok(Some(input));
                }
                return Ok(None);
            }
        };
        Ok(Some(Input::Pick(self.with_groups(took))))
    }

    /// An answer to a way of selecting that is collecting its points.
    fn continue_mode(&mut self, mut mode: SelectMode, input: Input) -> Result<Option<Input>> {
        let done = match input {
            Input::Cancel | Input::Pick(_) => return Ok(Some(input)),
            Input::Text(name) | Input::Keyword(name) if mode.kind == SelectKind::Group => {
                let members = pick::select_group(self.doc()?, &name);
                if members.is_none() {
                    self.echo(format!("No group named \"{}\".", name.trim()));
                }
                return Ok(members.map(Input::Pick));
            }
            // Ends a fence or polygon; one with too few points selects nothing.
            Input::Enter => true,
            Input::Point(p) if p.is_finite() && mode.points.len() < MAX_CORNERS && mode.kind != SelectKind::Group => {
                mode.points.push(p);
                mode.two_corners() && mode.points.len() > 1
            }
            Input::Keyword(k) if k == "Undo" => {
                mode.points.pop();
                false
            }
            _ => {
                self.echo("Invalid point.");
                false
            }
        };
        if done {
            self.selected_area = mode.area();
            return Ok(mode.select(self.doc()?).map(|took| Input::Pick(self.with_groups(took))));
        }
        self.select_mode = Some(mode);
        Ok(None)
    }
}
