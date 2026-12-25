//! From the model to the sheet: a drawing view's frame, as `drawing.view.inspect` reports it, and the outline a
//! device's box makes on the sheet.
//!
//! # Semantics
//! - A view looks along its direction; its sheet x is the model direction `x` and its sheet y the model
//!   direction `y`. A model point p lies at (p·x, p·y) on the view's plane, in model millimetres.
//! - The view's `extents` are what it draws on that plane, and its `boundary_mm` where that lands on the sheet,
//!   so a plane point q is at `boundary.min + (q − extents.min) × scale` on the sheet, in sheet millimetres
//!   from the sheet's bottom-left corner.
//! - A view turned on the sheet (`rotation`, degrees anticlockwise) gives its extents turned and its axes not, so the
//!   axes are turned here.
//! - A box's outline is the rectangle round its eight corners as the view sees them, clipped to the sheet: the
//!   footprint a person would pick it by. A box the view does not reach at all has no outline.
//!
//! Excludes: hidden-line work. The outline is where the device is, not which of its lines are seen.

use serde_json::Value;

use crate::Error;
use crate::layout::Block;

/// One view's frame on its sheet.
#[derive(Debug, Clone, PartialEq)]
pub struct ViewFrame {
    pub x: [f64; 3],
    pub y: [f64; 3],
    pub extents_min: [f64; 2],
    pub boundary_min: [f64; 2],
    /// Where the view's drawing ends on the sheet, top-right.
    pub boundary_max: [f64; 2],
    /// Paper millimetres per model millimetre.
    pub scale: f64,
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

impl ViewFrame {
    /// The middle of the view's drawing on the sheet, which SolidCraft places it by.
    pub fn middle(&self) -> [f64; 2] {
        [0, 1].map(|k| (self.boundary_min[k] + self.boundary_max[k]) / 2.0)
    }

    /// The sheet point of model point `p`.
    pub fn to_sheet(&self, p: [f64; 3]) -> [f64; 2] {
        let q = [dot(p, self.x), dot(p, self.y)];
        [self.boundary_min[0] + (q[0] - self.extents_min[0]) * self.scale, self.boundary_min[1] + (q[1] - self.extents_min[1]) * self.scale]
    }

    /// The outline of `b` on a sheet of `sheet` size: four corners anticlockwise from bottom-left, clipped to the
    /// sheet; `None` when the box lies wholly off it or shows as no area.
    pub fn outline(&self, b: &Block, sheet: [f64; 2]) -> Option<Vec<[f64; 2]>> {
        let mut lo = [f64::INFINITY; 2];
        let mut hi = [f64::NEG_INFINITY; 2];
        for i in 0..8 {
            let p = [
                if i & 1 == 0 { b.min[0] } else { b.max[0] },
                if i & 2 == 0 { b.min[1] } else { b.max[1] },
                if i & 4 == 0 { b.min[2] } else { b.max[2] },
            ];
            let s = self.to_sheet(p);
            for k in 0..2 {
                lo[k] = lo[k].min(s[k]);
                hi[k] = hi[k].max(s[k]);
            }
        }
        for k in 0..2 {
            lo[k] = lo[k].max(0.0);
            hi[k] = hi[k].min(sheet[k]);
        }
        if !(hi[0] > lo[0] && hi[1] > lo[1]) {
            return None;
        }
        Some(vec![[lo[0], lo[1]], [hi[0], lo[1]], [hi[0], hi[1]], [lo[0], hi[1]]])
    }

    /// The frame of a view from `drawing.view.inspect`'s reply.
    ///
    /// # Errors
    /// `command-failed` naming what is missing when the reply has no direction axes, extents, boundary or scale.
    pub fn from_inspect(reply: &Value) -> Result<ViewFrame, Error> {
        let missing = |what: &str| Error::command("drawing.view.inspect", format!("its reply has no {what}"));
        let v3 = |v: &Value| -> Option<[f64; 3]> { Some([v.get(0)?.as_f64()?, v.get(1)?.as_f64()?, v.get(2)?.as_f64()?]) };
        let v2 = |v: &Value| -> Option<[f64; 2]> { Some([v.get(0)?.as_f64()?, v.get(1)?.as_f64()?]) };
        let dir = &reply["direction"];
        let x = v3(&dir["x"]).ok_or_else(|| missing("direction x"))?;
        let y = v3(&dir["y"]).ok_or_else(|| missing("direction y"))?;
        let (sin, cos) = reply["rotation"].as_f64().unwrap_or(0.0).to_radians().sin_cos();
        let (x, y) = ([0, 1, 2].map(|k| x[k] * cos - y[k] * sin), [0, 1, 2].map(|k| x[k] * sin + y[k] * cos));
        let extents_min = v2(&reply["extents"]["min"]).ok_or_else(|| missing("extents"))?;
        let extents_max = v2(&reply["extents"]["max"]).ok_or_else(|| missing("extents"))?;
        let boundary_min = v2(&reply["boundary_mm"]["min"]).ok_or_else(|| missing("boundary"))?;
        let boundary_max = v2(&reply["boundary_mm"]["max"]).ok_or_else(|| missing("boundary"))?;
        let scale = match reply["settings"]["scale"]["value"].as_str().and_then(scale_of) {
            Some(s) => s,
            // The scale the boundary itself shows, along the view's wider side.
            None => {
                let k = if extents_max[0] - extents_min[0] >= extents_max[1] - extents_min[1] { 0 } else { 1 };
                let model = extents_max[k] - extents_min[k];
                if model <= 0.0 {
                    return Err(missing("scale"));
                }
                (boundary_max[k] - boundary_min[k]) / model
            }
        };
        Ok(ViewFrame { x, y, extents_min, boundary_min, boundary_max, scale })
    }
}

/// Paper millimetres per model millimetre of a `"paper:model"` scale such as `"1:5"`.
pub fn scale_of(text: &str) -> Option<f64> {
    let (a, b) = text.split_once(':')?;
    let a: f64 = a.trim().parse().ok()?;
    let b: f64 = b.trim().parse().ok()?;
    (a > 0.0 && b > 0.0 && a.is_finite() && b.is_finite()).then_some(a / b)
}

/// The largest drawing scale from ISO 5455's reductions (1:1, 1:2, 1:5, 1:10 and on by tens) at which `model`
/// millimetres fit in `room` paper millimetres, as its `"1:n"` text and paper-per-model factor.
pub fn fitting_scale(model: [f64; 2], room: [f64; 2]) -> (String, f64) {
    let mut n = 1.0_f64;
    loop {
        for m in [1.0, 2.0, 5.0] {
            let d = n * m;
            let s = 1.0 / d;
            if (model[0] * s <= room[0] && model[1] * s <= room[1]) || d >= 100_000.0 {
                return (format!("1:{d}"), s);
            }
        }
        n *= 10.0;
    }
}
