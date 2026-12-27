//! The symbol builder's edit tools: Move, Rotate, Mirror X, Mirror Y, Trim, Extend, Align in a row or a column, Array, Match properties, Fillet and Chamfer.
//!
//! # Semantics
//! - Each works on what is clicked, one undo step a change; the tool stays on until another is picked or Esc.
//! - Rotate turns what is clicked a quarter about its middle, taken to the grid, and Mirror swaps its sides about the same place.
//!   A connection point has neither; a text slot turns, as R turns it.
//! - Trim, Extend, Fillet and Chamfer are the canvas's own ([`ecad_engine::symbols::shape_edit`]).
//! - Align brings what is clicked in line with what was clicked first, by the middle of a shape, by a point's or a slot's own
//!   place. A connection point stays on the point grid: one that would leave it is refused.
//! - An array of a connection point numbers its copies on. A text slot has none: a device text has one slot.
//! - Match properties gives a text's height: a symbol's shapes have no colour or thickness of their own.

use ecad_engine::symbols::shape_edit::{Flipped, ShapeEdit, edited};
use ecad_model::{Primitive, Pt};
use ecad_text_macros::tr;

use crate::AppError;
use crate::library::builder::{Builder, Entry, Tool};
use crate::library::draft::{self, Draft, Picked};

/// Most an array makes, the shape itself counted.
const MOST: u32 = 100;

/// A size or a count asked for after the clicks, and what it is for.
#[derive(Debug, Clone, PartialEq)]
pub enum Asked {
    /// How many of `what`, each this far from the last.
    Count { what: Picked, by: Pt },
    /// The radius, or how far back a chamfer starts.
    Corner { round: bool, sides: [(usize, Pt); 2] },
}

impl Asked {
    /// Where on the drawing it is typed.
    pub(crate) fn at(&self, d: &Draft) -> Pt {
        match self {
            Asked::Count { what, by } => middle(d, *what).map_or(*by, |m| Pt::new(m.x + by.x, m.y + by.y)),
            Asked::Corner { sides: [_, (_, p)], .. } => *p,
        }
    }

    /// What its box is called.
    pub(crate) fn label(&self) -> &'static str {
        match self {
            Asked::Count { .. } => tr!("library.edit_tools.how_many"),
            Asked::Corner { round: true, .. } => tr!("library.edit_tools.radius"),
            Asked::Corner { round: false, .. } => tr!("library.edit_tools.distance"),
        }
    }
}

/// Where `what` is lined up by.
fn middle(d: &Draft, what: Picked) -> Option<Pt> {
    match what {
        Picked::Graphic(i) => {
            let (lo, hi) = ecad_model::geometry::geom::extents(std::slice::from_ref(d.shape.graphics.get(i)?))?;
            Some(Pt::new((lo.x + hi.x) / 2.0, (lo.y + hi.y) / 2.0))
        }
        Picked::Point(i) => d.shape.points.get(i).map(|p| p.at),
        Picked::Slot(i) => d.shape.slots.get(i).map(|s| s.at),
        Picked::Offer(_) => None,
    }
}

impl Draft {
    /// One of the canvas's edits of the shapes, as one step.
    ///
    /// # Errors
    /// The canvas's reason; nothing has changed.
    fn edit_shapes(&mut self, edit: ShapeEdit) -> Result<(), AppError> {
        let after = edited(&self.shape.graphics, edit).map_err(|e| AppError::refused(e.to_string()))?;
        self.step();
        // An offer names its text by its place.
        self.shape.offers.retain_mut(|o| match o {
            ecad_electrical::symbols::offers::Offer::Slot { graphic, .. } => match after.iter().position(|(was, _)| *was == Some(*graphic)) {
                Some(now) => {
                    *graphic = now;
                    true
                }
                None => false,
            },
            ecad_electrical::symbols::offers::Offer::Point { .. } => true,
        });
        self.shape.graphics = after.into_iter().map(|(_, g)| g).collect();
        Ok(())
    }

    /// Bring `what` in line with `with`, in a row or in a column.
    fn line_up(&mut self, what: Picked, with: Picked, row: bool) -> Result<(), AppError> {
        let (Some(a), Some(b)) = (middle(self, what), middle(self, with)) else { return Ok(()) };
        let by = if row { Pt::new(0.0, b.y - a.y) } else { Pt::new(b.x - a.x, 0.0) };
        if by.x.abs() < 1e-9 && by.y.abs() < 1e-9 { Ok(()) } else { self.move_by(what, by) }
    }

    /// `count` of `what` in all, each `by` from the last.
    fn array(&mut self, what: Picked, by: Pt, count: u32) -> Result<(), AppError> {
        let before = self.shape.clone();
        self.step();
        let places = (1..count).map(|k| Pt::new(by.x * f64::from(k), by.y * f64::from(k)));
        match what {
            Picked::Graphic(i) => {
                let Some(g) = before.graphics.get(i) else { return Ok(()) };
                self.shape.graphics.extend(places.map(|d| draft::moved(g, d)));
            }
            Picked::Point(i) => {
                let Some(p) = before.points.get(i) else { return Ok(()) };
                for d in places {
                    let at = Pt::new(p.at.x + d.x, p.at.y + d.y);
                    let full = self.shape.points.len() >= ecad_electrical::symbols::commands::MAX_POINTS;
                    if let Some(why) = self.point_refusal(at, None).or_else(|| full.then(|| tr!("library.edit_tools.too_many_points").to_string())) {
                        self.undo();
                        return Err(AppError::refused(why));
                    }
                    let key = self.next_point_key();
                    self.shape.points.push(ecad_model::ConnectionPointDef { key, label: None, at, ..p.clone() });
                }
            }
            Picked::Slot(_) | Picked::Offer(_) => {
                self.undo();
                return Err(AppError::refused(tr!("library.edit_tools.a_device_text_has_one_slot")));
            }
        }
        Ok(())
    }

    /// Give text `to` the height of text `from`.
    fn match_text(&mut self, from: Picked, to: Picked) -> Result<(), AppError> {
        let height = |w: Picked| match w {
            Picked::Graphic(i) => match self.shape.graphics.get(i) {
                Some(Primitive::Text { height, .. }) => Some((i, *height)),
                _ => None,
            },
            _ => None,
        };
        let (Some((_, from)), Some((i, now))) = (height(from), height(to)) else {
            return Err(AppError::refused(tr!("library.edit_tools.only_a_text_has_properties")));
        };
        if from != now {
            self.step();
            if let Some(Primitive::Text { height, .. }) = self.shape.graphics.get_mut(i) {
                *height = from;
            }
        }
        Ok(())
    }
}

impl Builder {
    /// A click of an edit tool at `raw`.
    pub(crate) fn edit_click(&mut self, raw: Pt) {
        if let Err(e) = self.edit_at(raw) {
            self.at_cursor = Some((e.to_string(), raw));
        }
    }

    fn edit_at(&mut self, raw: Pt) -> Result<(), AppError> {
        // The second click of a move or an array is a place, not a shape.
        if matches!(self.tool, Tool::Move | Tool::Array)
            && let Some((what, from)) = self.held.take()
        {
            let to = self.snap(raw);
            let by = Pt::new(to.x - from.x, to.y - from.y);
            if self.tool == Tool::Move {
                return self.draft.move_by(what, by);
            }
            if by.x.abs() > 1e-9 || by.y.abs() > 1e-9 {
                self.entry = Some((Entry::Asked(Asked::Count { what, by }), String::new()));
            }
            return Ok(());
        }
        let Some(what) = self.pick(raw).filter(|w| !matches!(w, Picked::Offer(_))) else { return Ok(()) };
        let shape = |w: Picked| match w {
            Picked::Graphic(i) => Ok(i),
            _ => Err(AppError::refused(tr!("library.edit_tools.click_a_shape_not_a_point"))),
        };
        match (self.tool, self.held) {
            (Tool::Rotate, _) if let Picked::Slot(i) = what => {
                self.draft.turn_slot(i);
                Ok(())
            }
            (Tool::Rotate | Tool::MirrorX | Tool::MirrorY, _) => {
                let i = shape(what)?;
                let about = self.snap(middle(&self.draft, what).unwrap_or(raw));
                self.draft.edit_shapes(match self.tool {
                    Tool::Rotate => ShapeEdit::Turn(i, about),
                    Tool::MirrorX => ShapeEdit::Flip(i, about, Flipped::LeftRight),
                    _ => ShapeEdit::Flip(i, about, Flipped::TopBottom),
                })
            }
            (Tool::Trim, _) => self.draft.edit_shapes(ShapeEdit::Trim(shape(what)?, raw)),
            (Tool::Extend, _) => self.draft.edit_shapes(ShapeEdit::Extend(shape(what)?, raw)),
            (Tool::AlignRow | Tool::AlignColumn, Some((with, _))) => self.draft.line_up(what, with, self.tool == Tool::AlignRow),
            (Tool::Match, Some((from, _))) => self.draft.match_text(from, what),
            (Tool::Match, None) => {
                self.draft.match_text(what, what)?;
                self.held = Some((what, raw));
                Ok(())
            }
            (Tool::Fillet | Tool::Chamfer, None) => {
                shape(what)?;
                self.held = Some((what, raw));
                Ok(())
            }
            (Tool::Fillet | Tool::Chamfer, Some((first, p))) => {
                let sides = [(shape(first)?, p), (shape(what)?, raw)];
                self.held = None;
                let asked = Asked::Corner { round: self.tool == Tool::Fillet, sides };
                self.entry = Some((Entry::Asked(asked), String::new()));
                Ok(())
            }
            (Tool::Move | Tool::Array, _) => {
                self.held = Some((what, self.snap(raw)));
                Ok(())
            }
            _ => {
                self.held = Some((what, raw));
                Ok(())
            }
        }
    }

    /// The number typed for `asked`.
    pub(crate) fn edit_typed(&mut self, asked: Asked, text: &str) {
        let at = asked.at(&self.draft);
        let text = text.trim().replace(',', ".");
        // Nothing typed: nothing done.
        if text.is_empty() {
            return;
        }
        let done = match asked {
            Asked::Count { what, by } => match text.parse::<u32>().ok().filter(|n| (2..=MOST).contains(n)) {
                Some(n) => self.draft.array(what, by, n),
                None => Err(AppError::refused(tr!("library.edit_tools.a_whole_number_to", most = MOST.to_string()))),
            },
            Asked::Corner { round, sides } => match text.parse::<f64>().ok().filter(|x| x.is_finite() && *x >= 0.0) {
                Some(x) => self.draft.edit_shapes(if round { ShapeEdit::Fillet(sides, x) } else { ShapeEdit::Chamfer(sides, x) }),
                None => Err(AppError::refused(tr!("library.edit_tools.a_length_in_mm"))),
            },
        };
        if let Err(e) = done {
            self.at_cursor = Some((e.to_string(), at));
        }
    }

    /// The intent line of an edit tool.
    pub(crate) fn edit_intent(&self) -> &'static str {
        match (self.tool, self.held.is_some()) {
            (Tool::Move, false) => tr!("library.edit_tools.move_click_what"),
            (Tool::Move, true) => tr!("library.edit_tools.move_click_where"),
            (Tool::Rotate, _) => tr!("library.edit_tools.rotate_click"),
            (Tool::MirrorX, _) => tr!("library.edit_tools.mirror_x_click"),
            (Tool::MirrorY, _) => tr!("library.edit_tools.mirror_y_click"),
            (Tool::Trim, _) => tr!("library.edit_tools.trim_click"),
            (Tool::Extend, _) => tr!("library.edit_tools.extend_click"),
            (Tool::AlignRow | Tool::AlignColumn, false) => tr!("library.edit_tools.align_click_what_stays"),
            (Tool::AlignRow, true) => tr!("library.edit_tools.align_click_to_its_height"),
            (Tool::AlignColumn, true) => tr!("library.edit_tools.align_click_under_it"),
            (Tool::Array, false) => tr!("library.edit_tools.array_click_what"),
            (Tool::Array, true) => tr!("library.edit_tools.array_click_where"),
            (Tool::Match, false) => tr!("library.edit_tools.match_click_from"),
            (Tool::Match, true) => tr!("library.edit_tools.match_click_to"),
            (Tool::Chamfer, false) => tr!("library.edit_tools.chamfer_click_first"),
            (Tool::Chamfer, true) => tr!("library.edit_tools.chamfer_click_second"),
            (_, false) => tr!("library.edit_tools.fillet_click_first"),
            (_, true) => tr!("library.edit_tools.fillet_click_second"),
        }
    }
}
