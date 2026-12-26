//! The canvas's edits of plain shapes, on shapes that are on no page: a symbol being drawn.

use ecad_canvas::Session;
use ecad_canvas::doc::{Common, Drawing, Handle};
use ecad_model::{Primitive, Pt};
use serde_json::{Value, json};

use crate::ProjectError;
use crate::convert::{kind_for_primitive, primitive_from};

/// One edit; a shape is named by its place in the list, and the point says which part of it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ShapeEdit {
    /// Take off the part at the point, up to the shapes that cross it.
    Trim(usize, Pt),
    /// Bring the end nearer the point on to the next shape.
    Extend(usize, Pt),
    /// Turn it a quarter anticlockwise about the point.
    Turn(usize, Pt),
    /// Mirror it about the point: left and right change places, or top and bottom.
    Flip(usize, Pt, Flipped),
    /// Round the corner of two shapes; the points are on the sides that stay.
    Fillet([(usize, Pt); 2], f64),
    /// Cut the corner of two shapes off, this far back along each.
    Chamfer([(usize, Pt); 2], f64),
}

/// Which sides of a mirrored shape change places.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Flipped {
    LeftRight,
    TopBottom,
}

/// A coordinate without the last digits a turn or a cut leaves on it (`5.000000000000001`).
fn tidy(p: &mut Pt) {
    for v in [&mut p.x, &mut p.y] {
        *v = (*v * 1e9).round() / 1e9 + 0.0;
    }
}

/// The symbol's shape for the canvas's.
fn tidied(kind: &ecad_canvas::doc::EntityKind) -> Option<Primitive> {
    let mut p = primitive_from(kind)?;
    match &mut p {
        Primitive::Line { a, b } => [a, b].into_iter().for_each(tidy),
        Primitive::Polyline { vertices, .. } => vertices.iter_mut().for_each(tidy),
        Primitive::Circle { center: at, .. } | Primitive::Arc { center: at, .. } | Primitive::Text { at, .. } | Primitive::Point { at } => tidy(at),
    }
    Some(p)
}

/// `shapes` after `edit`, in their order and each with its place before; one the edit made has none.
///
/// # Errors
/// The canvas's reason, in one sentence; nothing has changed.
pub fn edited(shapes: &[Primitive], edit: ShapeEdit) -> Result<Vec<(Option<usize>, Primitive)>, ProjectError> {
    let mut d = Drawing::new_metric();
    let handles: Vec<Handle> = shapes.iter().map(|p| d.add(Common::default(), kind_for_primitive(p))).collect();
    let name = |i: usize| handles.get(i).map(|h| h.hex()).ok_or(ProjectError::refused("That shape is not there any more."));
    let at = |p: Pt| json!([p.x, p.y]);
    let two = |[(a, p), (b, q)]: [(usize, Pt); 2]| Ok::<Value, ProjectError>(json!({"h1": name(a)?, "p1": at(p), "h2": name(b)?, "p2": at(q)}));
    let (command, mut params) = match edit {
        ShapeEdit::Trim(i, p) => ("trim", json!({"handle": name(i)?, "pick": at(p)})),
        ShapeEdit::Extend(i, p) => ("extend", json!({"handle": name(i)?, "pick": at(p)})),
        ShapeEdit::Turn(i, p) => ("rotate", json!({"handles": [name(i)?], "base": at(p), "angle": 90})),
        ShapeEdit::Flip(i, p, sides) => {
            let on = if sides == Flipped::LeftRight { Pt::new(p.x, p.y + 1.0) } else { Pt::new(p.x + 1.0, p.y) };
            ("mirror", json!({"handles": [name(i)?], "p1": at(p), "p2": at(on), "erase": true}))
        }
        ShapeEdit::Fillet(sides, _) => ("fillet", two(sides)?),
        ShapeEdit::Chamfer(sides, _) => ("chamfer", two(sides)?),
    };
    match edit {
        ShapeEdit::Fillet(_, radius) => params["radius"] = json!(radius),
        ShapeEdit::Chamfer(_, back) => params["d1"] = json!(back),
        ShapeEdit::Trim(..) | ShapeEdit::Extend(..) | ShapeEdit::Turn(..) | ShapeEdit::Flip(..) => {}
    }
    let mut s = Session::new();
    s.open_drawing(d, "", None);
    s.execute(command, &params).map_err(|e| ProjectError::refused(e.to_string()))?;
    let d = s.doc().map_err(|e| ProjectError::refused(e.to_string()))?;
    let shape = |e: &std::sync::Arc<ecad_canvas::doc::Entity>| {
        let p = tidied(&e.kind).ok_or(ProjectError::refused("A symbol can't hold the shape this makes."))?;
        Ok((handles.iter().position(|h| *h == e.handle), p))
    };
    d.model.iter().map(shape).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(a: (f64, f64), b: (f64, f64)) -> Primitive {
        Primitive::Line { a: Pt::new(a.0, a.1), b: Pt::new(b.0, b.1) }
    }

    #[test]
    fn a_line_is_trimmed_at_the_one_that_crosses_it_and_a_corner_rounded() {
        let cross = [line((0.0, 0.0), (20.0, 0.0)), line((10.0, -5.0), (10.0, 5.0))];
        let left = edited(&cross, ShapeEdit::Trim(0, Pt::new(15.0, 0.0))).unwrap();
        assert_eq!(left, vec![(Some(0), line((0.0, 0.0), (10.0, 0.0))), (Some(1), cross[1].clone())]);
        assert!(edited(&cross[..1], ShapeEdit::Trim(0, Pt::new(15.0, 0.0))).is_err(), "nothing crosses it");

        let corner = [line((0.0, 0.0), (20.0, 0.0)), line((20.0, 0.0), (20.0, 20.0))];
        let sides = [(0, Pt::new(5.0, 0.0)), (1, Pt::new(20.0, 15.0))];
        let round = edited(&corner, ShapeEdit::Fillet(sides, 5.0)).unwrap();
        assert_eq!(round[..2], [(Some(0), line((0.0, 0.0), (15.0, 0.0))), (Some(1), line((20.0, 5.0), (20.0, 20.0)))]);
        assert!(
            matches!(round[2], (None, Primitive::Arc { center, radius, .. }) if center.near(Pt::new(15.0, 5.0), 1e-9) && (radius - 5.0).abs() < 1e-9)
        );
        let cut = edited(&corner, ShapeEdit::Chamfer(sides, 5.0)).unwrap();
        assert_eq!(cut[..2], round[..2]);
        assert!(matches!(cut[2], (None, Primitive::Line { .. })));

        let slope = [line((0.0, 0.0), (10.0, 5.0))];
        let after = |edit| edited(&slope, edit).unwrap().remove(0).1;
        assert_eq!(after(ShapeEdit::Turn(0, Pt::new(0.0, 0.0))), line((0.0, 0.0), (-5.0, 10.0)));
        assert_eq!(after(ShapeEdit::Flip(0, Pt::new(5.0, 0.0), Flipped::LeftRight)), line((10.0, 0.0), (0.0, 5.0)));
        assert_eq!(after(ShapeEdit::Flip(0, Pt::new(0.0, 0.0), Flipped::TopBottom)), line((0.0, 0.0), (10.0, -5.0)));
    }
}
