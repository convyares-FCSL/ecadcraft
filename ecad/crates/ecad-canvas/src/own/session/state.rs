// Adapted from CADCraft, Copyright (c) 2026 ArtCraft Team and the CADCraft contributors, MIT OR Apache-2.0.
//! An open drawing: what it holds, its undo steps, its selection and the part of it in view.

use std::sync::Arc as Shared;
use std::sync::atomic::{AtomicU64, Ordering};

use serde::{Deserialize, Serialize};

use crate::own::cmd::Taken;
use crate::own::doc::{Drawing, Entity, Handle, Space};
use crate::own::geom::{Bounds2, Vec2};

/// The part of the page the window shows: its middle, and how much of the page fits from top to bottom.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct View {
    pub center: Vec2,
    pub height: f64,
}

impl Default for View {
    /// An A4 page lying down.
    fn default() -> Self {
        View { center: Vec2::new(148.5, 105.0), height: 297.0 }
    }
}

impl View {
    fn usable(&self) -> bool {
        self.center.is_finite() && self.height.is_finite() && self.height > 1e-12
    }

    /// The view that shows all of `b`, with `room` around it (1 is none), in a window this much wider than high.
    pub fn showing(b: Bounds2, aspect: f64, room: f64) -> View {
        View { center: b.center(), height: b.height().max(b.width() / aspect.max(1e-6)).max(1e-6) * room }
    }
}

/// The drawing before a command, to go back to.
#[derive(Clone, Debug)]
pub struct Snapshot {
    /// The command's name, as a menu shows it.
    pub label: String,
    pub doc: Shared<Drawing>,
    pub selection: Vec<Handle>,
}

/// Most undo steps a drawing keeps.
const MAX_UNDO: usize = 1000;
/// Most earlier views a drawing keeps.
const MAX_VIEWS: usize = 50;

/// An open drawing.
#[derive(Clone, Debug)]
pub struct DocState {
    pub doc: Shared<Drawing>,
    /// The steps to undo, last one last; empty for a drawing with an owner, who keeps them.
    pub undo: Vec<Snapshot>,
    pub redo: Vec<Snapshot>,
    pub selection: Vec<Handle>,
    /// What the last command worked on: "Previous".
    pub previous_selection: Vec<Handle>,
    pub path: Option<String>,
    pub title: String,
    /// The drawing as last saved.
    pub saved: Shared<Drawing>,
    /// Goes up with every change, so what is made from the drawing knows when to make it again.
    pub revision: u64,
    /// The views before this one, last one last.
    pub view_history: Vec<View>,
    /// What the last ERASE took, for OOPS.
    pub(in crate::own) erased: Vec<Taken>,
    /// This drawing's number: no other gets it while the program runs.
    pub uid: u64,
    /// The view of each space, so of the page alone. None: as in a new drawing.
    pub views: Vec<(Space, View)>,
    /// The space shown. With the two below it goes when the project stops putting them back to nothing.
    pub space: Space,
    pub mspace: Option<usize>,
    pub block_edit: Option<usize>,
}

impl DocState {
    pub fn new(doc: Drawing, title: &str, path: Option<String>) -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        let doc = Shared::new(doc);
        DocState {
            saved: doc.clone(),
            doc,
            undo: Vec::new(),
            redo: Vec::new(),
            selection: Vec::new(),
            previous_selection: Vec::new(),
            path,
            title: title.into(),
            revision: 1,
            view_history: Vec::new(),
            erased: Vec::new(),
            uid: NEXT.fetch_add(1, Ordering::Relaxed),
            views: Vec::new(),
            space: Space::Model,
            mspace: None,
            block_edit: None,
        }
    }

    /// Whether it changed since it was saved.
    pub fn is_dirty(&self) -> bool {
        !Shared::ptr_eq(&self.doc, &self.saved)
    }

    /// Whether `e` is drawn.
    pub fn shows(&self, e: &Entity) -> bool {
        self.doc.is_visible(e)
    }

    pub fn view(&self) -> View {
        self.views.first().map(|(_, v)| *v).unwrap_or_default()
    }

    /// Shows `v` and keeps the view before it. `false`: `v` can't be shown and nothing changed.
    pub fn set_view(&mut self, v: View) -> bool {
        let old = self.view();
        if !self.set_view_quiet(v) {
            return false;
        }
        if old != v {
            self.view_history.push(old);
            let over = self.view_history.len().saturating_sub(MAX_VIEWS);
            self.view_history.drain(..over);
        }
        true
    }

    /// Shows `v` without keeping the view before it: a step of a pan or a turn of the wheel.
    pub fn set_view_quiet(&mut self, v: View) -> bool {
        let usable = v.usable();
        if usable {
            self.views = vec![(Space::Model, v)];
        }
        usable
    }

    /// Adds an undo step; what was undone can't be done again.
    pub(super) fn push_undo(&mut self, step: Snapshot) {
        self.redo.clear();
        self.undo.push(step);
        let over = self.undo.len().saturating_sub(MAX_UNDO);
        self.undo.drain(..over);
    }

    /// Goes to `step`, with nothing selected, and gives back the step that returns here.
    pub(super) fn swap(&mut self, step: Snapshot) -> Snapshot {
        self.revision += 1;
        let doc = std::mem::replace(&mut self.doc, step.doc);
        Snapshot { label: step.label, doc, selection: std::mem::take(&mut self.selection) }
    }
}
