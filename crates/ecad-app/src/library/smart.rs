//! The smart options of the symbol being drawn: ready-drawn contacts, and a part of the drawing that repeats.
//!
//! # Semantics
//! - A draft holds what a person drew once, with what each piece does when there are more in lists beside the pieces ([`Roles`]). A list that is shorter
//!   than its pieces says nothing of the rest.
//! - What comes of it is the model's to say ([`ecad_model::objects::smart`]): the draft is turned into what a symbol stores ([`stored`]), and drawn from
//!   that.

use std::collections::BTreeSet;

pub use ecad_model::objects::smart::{Allowed, Direction, MOST, Numbers, Repeat, Role, SPACING, WorkedBy, can_stretch, contact_labels, scale_at};
use ecad_model::objects::smart::{ContactStand, Once, Picture, Smart};
use ecad_model::{Primitive, Pt};
use serde::{Deserialize, Serialize};

use crate::library::draft::Shape;

/// Two lengths this near are the same.
const NEAR: f64 = 1e-6;

/// The roles of a shape's graphics and points, by their places.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct Roles {
    pub graphics: Vec<Option<Role>>,
    pub points: Vec<Option<Role>>,
}

/// The role at `i` of `list`.
pub fn role_at(list: &[Option<Role>], i: usize) -> Option<Role> {
    list.get(i).copied().flatten()
}

/// Gives place `i` of `list` the role `to`.
pub fn set_role_at(list: &mut Vec<Option<Role>>, i: usize, to: Option<Role>) {
    if list.len() <= i {
        list.resize(i + 1, None);
    }
    if let Some(role) = list.get_mut(i) {
        *role = to;
    }
}

/// Takes place `i` out of `list`, as its piece was.
pub fn forget_at(list: &mut Vec<Option<Role>>, i: usize) {
    if i < list.len() {
        list.remove(i);
    }
}

/// One contact: the positions it is closed in, by their places.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Contact {
    pub closed_in: BTreeSet<usize>,
}

/// Ready-drawn contacts beside one another.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Contacts {
    pub list: Vec<Contact>,
    pub spacing: f64,
    pub worked_by: WorkedBy,
    /// Where the first one stands.
    #[serde(default)]
    pub at: [f64; 2],
}

/// How contacts stand. `names` is empty where the drawing has no scale of them.
#[derive(Debug, Clone, Copy)]
pub struct Stands<'a> {
    pub names: &'a [String],
    pub rest: usize,
    /// The one it is drawn in.
    pub at: usize,
}

/// What the symbol of `shape` is made of, as it is stored. `None`: it is as it is drawn.
pub fn stored(shape: &Shape) -> Option<Smart> {
    if shape.repeat.is_none() && shape.contacts.is_none() {
        return None;
    }
    // Without a repeat nothing does anything when there are more.
    let more = |list: &[Option<Role>], i: usize| shape.repeat.as_ref().and_then(|_| role_at(list, i));
    let contacts = shape.contacts.as_ref().map(|c| ecad_model::objects::smart::Contacts {
        at: Pt::new(c.at[0], c.at[1]),
        spacing: c.spacing,
        worked_by: c.worked_by,
    });
    Some(Smart {
        graphics: shape.graphics.iter().enumerate().map(|(i, g)| Once { piece: g.clone(), more: more(&shape.roles.graphics, i) }).collect(),
        points: shape.points.iter().enumerate().map(|(i, p)| Once { piece: p.clone(), more: more(&shape.roles.points, i) }).collect(),
        repeat: shape.repeat.clone(),
        contacts,
    })
}

/// `shape` as it is drawn, with nothing that goes on.
pub(crate) fn as_drawn(shape: &Shape) -> Smart {
    let once = |piece| Once { piece, more: None };
    Smart {
        graphics: shape.graphics.iter().cloned().map(once).collect(),
        points: shape.points.iter().cloned().map(|piece| Once { piece, more: None }).collect(),
        repeat: None,
        contacts: None,
    }
}

/// The symbol of `shape` with `count` repeats, without the contacts.
pub fn repeated(shape: &Shape, count: usize) -> Shape {
    with(shape, stored(&Shape { contacts: None, ..shape.clone() }).map(|s| s.picture(Some(count), &[], &[])))
}

/// The whole symbol of `shape`, with its contacts standing as `stands` says.
pub fn made(shape: &Shape, stands: Stands<'_>) -> Shape {
    let names = |c: &Contact| c.closed_in.iter().filter_map(|p| stands.names.get(*p)).cloned().collect();
    let of = |(number, c): (usize, &Contact)| ContactStand {
        number,
        closed_at_rest: c.closed_in.contains(&stands.rest),
        closed: c.closed_in.contains(&stands.at),
        closed_in: names(c),
    };
    let all: Vec<ContactStand> = shape.contacts.iter().flat_map(|c| &c.list).enumerate().map(of).collect();
    with(shape, stored(shape).map(|s| s.picture(None, &all, stands.names)))
}

/// `shape` with `picture` in place of what was drawn once.
fn with(shape: &Shape, picture: Option<Picture>) -> Shape {
    match picture {
        Some(Picture { graphics, points }) => Shape { graphics, points, ..shape.clone() },
        None => shape.clone(),
    }
}

/// How far contact `i` is from the first.
pub fn contact_x(contacts: &Contacts, i: usize) -> f64 {
    contacts.spacing * i as f64
}

/// The roles to begin with when Repeat is added to `shape`: the `picked` pieces repeat, or all of them when none is. A line from one to the next lies
/// between, and a closed shape round them all stretches. `picked` counts the graphics first, then the points.
pub fn first_roles(shape: &Shape, picked: &BTreeSet<usize>, repeat: &Repeat) -> Roles {
    let direction = repeat.direction;
    let joins = |g: &Primitive| match g {
        Primitive::Line { a, b } => {
            (direction.aside(*a) - direction.aside(*b)).abs() < NEAR
                && ((direction.along(*a) - direction.along(*b)).abs() - repeat.spacing).abs() < NEAR
        }
        _ => false,
    };
    let graphics = shape.graphics.len();
    let is_picked = |i: usize| picked.is_empty() || picked.contains(&i);
    let of = |i: usize, g: &Primitive| match g {
        _ if joins(g) => Some(Role::Between),
        _ if is_picked(i) => Some(Role::Repeats),
        Primitive::Polyline { vertices, closed: true, .. } if is_round(shape, picked, vertices) => Some(Role::Stretches),
        _ => None,
    };
    Roles {
        graphics: shape.graphics.iter().enumerate().map(|(i, g)| of(i, &g.shape)).collect(),
        points: (0..shape.points.len()).map(|i| is_picked(graphics + i).then_some(Role::Repeats)).collect(),
    }
}

/// Whether the corners `round` have every picked graphic within them.
fn is_round(shape: &Shape, picked: &BTreeSet<usize>, round: &[Pt]) -> bool {
    let all: Vec<Primitive> = picked.iter().filter_map(|i| shape.graphics.get(*i)).map(|g| g.shape.clone()).collect();
    let outer = Primitive::Polyline { vertices: round.to_vec(), closed: true, bulges: Default::default() };
    let (Some((lo, hi)), Some((low, high))) = (ecad_model::geometry::geom::extents(&[outer]), ecad_model::geometry::geom::extents(&all)) else {
        return false;
    };
    low.x >= lo.x - NEAR && low.y >= lo.y - NEAR && high.x <= hi.x + NEAR && high.y <= hi.y + NEAR
}

#[cfg(test)]
mod tests {
    use super::*;
    use ecad_model::{ConnectionPointDef, Graphic, PointKey};

    #[test]
    fn what_joins_and_what_goes_round_is_found() {
        let line = |a: (f64, f64), b: (f64, f64)| Graphic::from(Primitive::Line { a: Pt::new(a.0, a.1), b: Pt::new(b.0, b.1) });
        let round = vec![Pt::new(-3.0, -4.0), Pt::new(3.0, -4.0), Pt::new(3.0, 8.0), Pt::new(-3.0, 8.0)];
        let round = Primitive::Polyline { vertices: round, closed: true, bulges: Default::default() };
        let point = |key: &str, y: f64| ConnectionPointDef {
            key: PointKey::def(key),
            label: None,
            at: Pt::new(0.0, y),
            accepts: Default::default(),
            polarity: None,
            role: None,
            earth: None,
        };
        let shape = Shape {
            graphics: vec![line((0.0, 5.0), (0.0, -3.0)), line((0.0, 5.0), (10.0, 5.0)), round.into(), line((4.0, 0.0), (6.0, 0.0))],
            points: vec![point("1", 10.0), point("2", -5.0)],
            ..Shape::default()
        };
        let roles = first_roles(&shape, &BTreeSet::from([0, 5]), &Repeat::default());
        assert_eq!(roles.graphics, [Some(Role::Repeats), Some(Role::Between), Some(Role::Stretches), None]);
        assert_eq!(roles.points, [None, Some(Role::Repeats)], "the feed is there once");
    }
}
