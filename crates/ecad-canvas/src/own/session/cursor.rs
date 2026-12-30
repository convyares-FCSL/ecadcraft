// Adapted from CADCraft, Copyright (c) 2026 ArtCraft Team and the CADCraft contributors, MIT OR Apache-2.0.
//! Where the cursor is while a point is asked for: on a snap, a tracking path, the grid, or straight from the last point.

use super::Session;
use crate::own::geom::Vec2;
use crate::own::snap::tracking::{Aim, CursorSnap, Grid};
use crate::own::snap::{Look, grid_snap, mode};

/// How near the cursor comes to a path before it keeps to it, in pixels.
const PATH_REACH: f64 = 6.0;

impl Session {
    /// Moves the cursor to `raw` or to what it means there, at `now` seconds on any clock that only goes forward. `shift`
    /// turns ortho the other way for as long as it is held.
    pub fn move_cursor(&mut self, raw: Vec2, now: f64, shift: bool) -> CursorSnap {
        let mut to = CursorSnap { point: raw, snap: None, track: None, wait: false };
        let prompt = self.current_prompt().filter(super::Prompt::asks_place);
        if prompt.is_none() {
            self.tracker = Default::default();
        }
        if let Some(prompt) = prompt.filter(|_| raw.is_finite() && self.pending_window.is_none())
            && let Ok(d) = self.state().map(|st| st.doc.clone())
        {
            let (s, pixel) = (self.drafting_settings(), self.pixel_size());
            let ortho = s.orthomode != shift;
            let origin = d.header.point("SNAPBASE").map(|p| p.xy()).filter(|p| p.is_finite()).unwrap_or(Vec2::ZERO);
            let grid = Grid { unit: s.snapunit, origin, angle: super::from_degrees(d.header.f64("SNAPANG", 0.0)) };
            let beside = if s.snapmode && !prompt.on_grid && !prompt.held { self.beside_grid(raw, &grid) } else { None };
            let grid = Grid { origin: beside.map_or(grid.origin, |by| grid.origin - by), ..grid };
            // A snap typed for this one point is still taken.
            let kept = prompt.held || (s.snapmode && (prompt.on_grid || beside.is_some()));
            let osmode = self.typed_snap().unwrap_or(if kept { mode::OFF } else { s.osmode });
            let aim = Aim {
                look: Look { cursor: raw, aperture: pixel * s.aperture, osmode, base: prompt.base, deferred: prompt.deferred },
                reach: pixel * PATH_REACH,
                tracking: s.otrack && !kept,
                polar: (s.polarmode && !ortho && !kept).then_some(s.polarang),
                ortho: ortho && !prompt.corner,
                grid: s.snapmode.then_some(grid),
                now,
            };
            to = self.tracker.cursor(&d, &aim);
        }
        self.cursor = to.point;
        self.pointed = (to.snap.is_none() && to.track.is_none()).then_some((raw, to.point));
        self.cursor_deferred = to.snap.and_then(|h| h.deferred);
        to
    }

    /// How far from the cursor at `raw` a shape that belongs on the grid follows it, where the running command moves one and
    /// does not turn or size it: one that stands on the grid now, else the first.
    fn beside_grid(&self, raw: Vec2, grid: &Grid) -> Option<Vec2> {
        let drag = self.running.as_ref()?.look(|m| m.drag(self, raw)).flatten()?;
        let m = drag.matrix;
        let origin = m.apply(Vec2::ZERO);
        if !m.apply(Vec2::new(1.0, 0.0)).near(origin + Vec2::new(1.0, 0.0), 1e-9)
            || !m.apply(Vec2::new(0.0, 1.0)).near(origin + Vec2::new(0.0, 1.0), 1e-9)
        {
            return None;
        }
        let stand = self.owner_drag_on_grid(&drag);
        let on = stand.iter().find(|p| grid_snap(**p, grid.unit, grid.origin, grid.angle).near(**p, 1e-6));
        Some(m.apply(*on.or_else(|| stand.first())?) - raw)
    }

    /// Where the pointer is, when the grid holds the cursor beside it: what a person points at is there, not on the grid.
    pub fn pointed_at(&self) -> Option<Vec2> {
        self.pointed.filter(|(_, at)| *at == self.cursor).map(|(raw, _)| raw)
    }

    /// Whether `p` is where the cursor was put by the snap `kind`, one of those that follow a path.
    pub(super) fn on_path_of(&self, kind: u32, p: Vec2) -> bool {
        use crate::own::snap::tracking::PathKind;
        let kind = match kind {
            mode::EXT => PathKind::Extension,
            mode::PAR => PathKind::Parallel,
            mode::APP => PathKind::Apparent,
            _ => return false,
        };
        self.tracker.last.as_ref().is_some_and(|t| t.point.near(p, 1e-9) && t.paths.iter().any(|path| path.kind == kind))
    }
}
