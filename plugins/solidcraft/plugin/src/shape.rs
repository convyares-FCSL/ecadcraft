//! What shape a part has: the faces and edges of its bodies, so that a view is drawn again only when the shape has changed.
//!
//! # Semantics
//! - Every number is taken from the corner of the part's own box, before its turn, so a part that was moved or turned is the same.
//! - Two shapes are the **same** when each face and edge of one has its own in the other within [`SAME_MM`]. SolidCraft may give
//!   them in another order and with other last digits, so they are paired, never compared as text.
//! - SolidCraft gives the faces of a body in one reply of at most 1 MiB, and a longer one ends the run. A body that might pass it is
//!   not read. With all else the same and its volume, area and centre too, it is **not sure**: those miss a hole that was moved round.
//!
//! Excludes: the views (`part_view`) and where shapes are kept (`kept`).

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::entries::MAX_REPLY_BYTES;
use crate::facing::Pose;
use crate::scan::Scan;
use crate::{Error, Host};

/// How far apart, in millimetres, two faces or edges may be and still be one.
pub const SAME_MM: f64 = 0.01;
/// Units of the numbers kept, in a millimetre.
const UNITS: f64 = 10_000.0;
/// [`SAME_MM`] in those units, with one more for the rounding.
const SAME: i64 = 101;
/// More bytes than SolidCraft's reply takes for one face, for one edge and for the rest of it.
const FACE_BYTES: u64 = 450;
const EDGE_BYTES: u64 = 350;
const OTHER_BYTES: u64 = 1000;

/// One body of a part, as `inspect.measure` gives it.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Counted {
    /// Its name in the design.
    pub name: String,
    pub faces: u64,
    pub edges: u64,
    pub volume: f64,
    pub area: f64,
    pub centre: [f64; 3],
}

impl Counted {
    /// Whether its faces and edges are sure to fit a reply.
    pub fn is_readable(&self) -> bool {
        (self.faces * FACE_BYTES).max(self.edges * EDGE_BYTES) + OTHER_BYTES <= MAX_REPLY_BYTES as u64
    }
}

/// A body whose faces were not read: its volume, area and centre.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Unread {
    name: String,
    volume: f64,
    area: f64,
    centre: [i64; 3],
}

/// The shape of a part.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Shape {
    /// The box's sides.
    size: [i64; 3],
    /// How far behind the front of the box its face cuts it, for a part that passes through its face.
    cut: Option<i64>,
    bodies: usize,
    /// Kind, root of the area, middle, radius.
    faces: Vec<[i64; 6]>,
    /// Length, middle, and the middle between its ends.
    edges: Vec<[i64; 7]>,
    unread: Vec<Unread>,
}

/// How a shape compares with one kept.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Same {
    Yes,
    No,
    /// The bodies that cannot be compared.
    NotSure(Vec<String>),
}

fn units(v: f64) -> i64 {
    (v * UNITS).round() as i64
}

fn kind(word: &[u8]) -> i64 {
    ["plane", "cylinder", "cone", "sphere", "torus", "spline"].iter().position(|w| w.as_bytes() == word).map_or(-1, |i| i as i64)
}

/// Each entry of the list `of` in `reply`, read by `each`.
fn entries(reply: &str, of: &str, each: impl FnMut(&mut Scan) -> Option<()>) -> Option<()> {
    let (mut each, mut found) = (each, false);
    Scan::new(reply).object(|s, key| {
        if key != of.as_bytes() {
            return s.skip();
        }
        found = true;
        s.list(&mut each)
    })?;
    found.then_some(())
}

impl Shape {
    /// The shape of `bodies`, in the box of `size`; `local` gives a place in the cabinet its place in that box.
    ///
    /// # Errors
    /// Whatever a command refuses.
    pub fn read(
        host: &mut dyn Host, bodies: &[Counted], size: [f64; 3], cut: Option<f64>, local: &dyn Fn([f64; 3]) -> [f64; 3],
    ) -> Result<Shape, Error> {
        let mut shape = Shape { size: size.map(units), cut: cut.map(units), bodies: bodies.len(), ..Shape::default() };
        let frame = host.frame();
        let within = |p: Option<[f64; 3]>| p.map_or([0; 3], |p| local(p).map(units));
        // The places in the long replies are the design's.
        let at = |p: Option<[f64; 3]>| within(p.map(|p| frame.to_cabinet(p)));
        for b in bodies {
            if !b.is_readable() {
                shape.unread.push(Unread { name: b.name.clone(), volume: b.volume, area: b.area, centre: within(Some(b.centre)) });
                continue;
            }
            let ask = json!({"body": b.name});
            let unlike = |command: &str| Error::command(command, format!("its reply for `{}` is not one the plugin reads", b.name));
            entries(&host.run_text("model.faces", &ask)?, "faces", |s| {
                let (mut face, mut centre) = ([-1, 0, 0, 0, 0, 0], None);
                s.object(|s, key| {
                    match key {
                        b"surface_type" => face[0] = kind(s.word()?),
                        b"area" => face[1] = units(s.number()?.max(0.0).sqrt()),
                        b"centroid" => centre = s.maybe(Scan::point)?,
                        b"cylinder" => {
                            s.maybe(|s| s.object(|s, key| if key == b"radius" { s.number().map(|r| face[5] = units(r)) } else { s.skip() }))?;
                        }
                        _ => s.skip()?,
                    }
                    Some(())
                })?;
                [face[2], face[3], face[4]] = at(centre);
                shape.faces.push(face);
                Some(())
            })
            .ok_or_else(|| unlike("model.faces"))?;
            entries(&host.run_text("model.edges", &ask)?, "edges", |s| {
                let (mut length, mut points) = (0.0, [None; 3]);
                s.object(|s, key| {
                    match key {
                        b"length" => length = s.number()?,
                        b"start" => points[0] = s.maybe(Scan::point)?,
                        b"mid" => points[1] = s.maybe(Scan::point)?,
                        b"end" => points[2] = s.maybe(Scan::point)?,
                        _ => s.skip()?,
                    }
                    Some(())
                })?;
                let [a, [x, y, z], b] = points.map(at);
                shape.edges.push([units(length), x, y, z, (a[0] + b[0]) / 2, (a[1] + b[1]) / 2, (a[2] + b[2]) / 2]);
                Some(())
            })
            .ok_or_else(|| unlike("model.edges"))?;
        }
        Ok(shape)
    }

    /// This shape of a part in `pose`, before its turn, as the part stands seen from the cabinet's left: in the box that [`Pose::from_left`] has.
    pub fn from_left(mut self, pose: &Pose) -> Shape {
        let stood = |[x, y, z]: [i64; 3]| pose.stood([x, y, z].map(|v| v as f64 / UNITS)).map(units);
        self.size = pose.from_left().size().map(units);
        self.cut = None;
        for [_, _, x, y, z, _] in &mut self.faces {
            [*x, *y, *z] = stood([*x, *y, *z]);
        }
        for [_, x, y, z, a, b, c] in &mut self.edges {
            [*x, *y, *z] = stood([*x, *y, *z]);
            [*a, *b, *c] = stood([*a, *b, *c]);
        }
        for u in &mut self.unread {
            u.centre = stood(u.centre);
        }
        self
    }

    /// The shape of what this and `other` are of, in the box of this one.
    pub fn with(mut self, other: Shape) -> Shape {
        self.bodies += other.bodies;
        self.faces.extend(other.faces);
        self.edges.extend(other.edges);
        self.unread.extend(other.unread);
        self
    }

    /// How many faces, edges and bodies it has and the sides of its box: shapes that differ in these are not the same.
    pub fn quick(&self) -> Quick {
        Quick { counts: [self.faces.len(), self.edges.len(), self.bodies], size: self.size }
    }

    pub fn compare(&self, kept: &Shape) -> Same {
        let near = |a: i64, b: i64| (a - b).abs() <= SAME;
        let cut = match (self.cut, kept.cut) {
            (Some(a), Some(b)) => near(a, b),
            (a, b) => a == b,
        };
        if !(self.quick().is_near(&kept.quick()) && cut && paired(&self.faces, &kept.faces) && paired(&self.edges, &kept.edges)) {
            return Same::No;
        }
        if self.unread.is_empty() && kept.unread.is_empty() {
            return Same::Yes;
        }
        let alike = |a: &Unread, b: &Unread| {
            let close = |x: f64, y: f64| (x - y).abs() <= 1e-6 * x.abs() + 1e-3;
            close(a.volume, b.volume) && close(a.area, b.area) && a.centre.iter().zip(b.centre).all(|(x, y)| near(*x, y))
        };
        let all = self.unread.len() == kept.unread.len() && self.unread.iter().zip(&kept.unread).all(|(a, b)| alike(a, b));
        if all { Same::NotSure(self.unread.iter().map(|u| u.name.clone()).collect()) } else { Same::No }
    }

    pub fn to_json(&self) -> Value {
        // Numbers and texts only, which JSON always holds.
        serde_json::to_value(self).unwrap_or_default()
    }
}

/// What tells most shapes apart without comparing them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Quick {
    counts: [usize; 3],
    size: [i64; 3],
}

impl Quick {
    pub fn is_near(&self, other: &Quick) -> bool {
        self.counts == other.counts && self.size.iter().zip(other.size).all(|(a, b)| (a - b).abs() <= SAME)
    }
}

/// Whether each of `a` has its own in `b` with every number within [`SAME`].
fn paired<const N: usize>(a: &[[i64; N]], b: &[[i64; N]]) -> bool {
    let near = |x: &[i64; N], y: &[i64; N]| x.iter().zip(y).all(|(p, q)| (p - q).abs() <= SAME);
    let mut used = vec![false; b.len()];
    a.len() == b.len()
        && a.iter().enumerate().all(|(i, x)| {
            // Mostly they come in the same order.
            let fits = |j: &usize, used: &[bool]| used.get(*j) == Some(&false) && b.get(*j).is_some_and(|y| near(x, y));
            let found = Some(i).filter(|j| fits(j, &used)).or_else(|| (0..b.len()).find(|j| fits(j, &used)));
            found.and_then(|j| used.get_mut(j)).map(|u| *u = true).is_some()
        })
}
