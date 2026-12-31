//! The door as it stands in 3D, which may be open: where its hinges are and how far it has to turn to be shut.
//!
//! # Semantics
//! - A door that is shut lies along the front of the enclosure. One that stands open is turned about an upright line at the end of it
//!   that is nearest to a front corner of the enclosure: that end has the hinges.
//! - A part stands on an open door ([`Open::carries`]) when it is in front of it or behind it and at most
//!   [`REACH_MM`](crate::standing::REACH_MM) clear of it.
//! - A door that is tilted, or stands away from the enclosure's corners, is not guessed at: the person is told to shut it.
//!
//! Excludes: turning it (`studio`).

use std::f64::consts::TAU;

use serde::Deserialize;
use serde_json::json;

use crate::block::Block;
use crate::design::Built;
use crate::facing::Side;
use crate::part_view::Mm;
use crate::standing::{OUT_MM, REACH_MM};
use crate::{Error, Host};

/// How far, in millimetres, the end of a door may be from the enclosure's corner and still be hinged there.
const HINGE_MM: f64 = 150.0;
/// A door open by less than this, in radians, is shut.
const SHUT: f64 = 0.0005;

/// A door that stands open, in the cabinet's x and y.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Open {
    /// Its hinges, and the angle in radians that shuts it.
    pub(crate) hinge: Mm,
    pub(crate) angle: f64,
    /// The direction along it and that across it, and what it takes up in each.
    along: Mm,
    across: Mm,
    long: Mm,
    thick: Mm,
    high: Mm,
}

#[derive(Deserialize)]
struct Faces {
    faces: Vec<Face>,
}

#[derive(Deserialize)]
struct Face {
    area: f64,
    plane_normal: Option<[f64; 3]>,
}

#[derive(Deserialize)]
struct Edges {
    edges: Vec<Edge>,
}

#[derive(Deserialize)]
struct Edge {
    start: Option<[f64; 3]>,
    end: Option<[f64; 3]>,
}

fn dot(a: Mm, b: Mm) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}

fn parsed<T: for<'a> Deserialize<'a>>(host: &mut dyn Host, command: &str, body: &str) -> Result<T, Error> {
    let reply = host.run_text(command, &json!({"body": body}))?;
    serde_json::from_str(&reply).map_err(|e| Error::command(command, e.to_string()))
}

fn shut_it(why: &str) -> Error {
    Error::Unsupported(format!("the door {why}: shut it in 3D, then export again"))
}

/// How `door` stands open, or `None` when it is shut. `looks_shut` says that its box lies flat across the front, which is believed
/// of a door whose faces do not say.
///
/// # Errors
/// `unsupported`, in words, for a door that cannot be shut; whatever a command refuses.
pub(crate) fn open(host: &mut dyn Host, door: &Built, enclosure: Option<&Block>, looks_shut: bool) -> Result<Option<Open>, Error> {
    let unsure = |why: &str| if looks_shut { Ok(None) } else { Err(shut_it(why)) };
    let largest = door.bodies.iter().max_by(|a, b| a.counted.area.total_cmp(&b.counted.area));
    let Some(body) = largest.filter(|b| b.counted.is_readable()) else { return unsure("cannot be read") };
    let frame = host.frame();
    let faces: Faces = parsed(host, "model.faces", &body.counted.name)?;
    let flat = faces.faces.iter().filter_map(|f| Some((f.area, frame.to_cabinet(f.plane_normal?)))).max_by(|a, b| a.0.total_cmp(&b.0));
    let Some((_, [x, y, _])) = flat.filter(|(_, n)| n[2].abs() < 1e-3) else { return unsure("does not stand upright") };
    let edges: Edges = parsed(host, "model.edges", &body.counted.name)?;
    let (along, across) = ([-y, x], [x, y]);
    let (mut long, mut thick) = ([f64::INFINITY, f64::NEG_INFINITY], [f64::INFINITY, f64::NEG_INFINITY]);
    for p in edges.edges.iter().flat_map(|e| [e.start, e.end]).flatten().map(|p| frame.to_cabinet(p)) {
        for (range, way) in [(&mut long, along), (&mut thick, across)] {
            let v = dot([p[0], p[1]], way);
            *range = [range[0].min(v), range[1].max(v)];
        }
    }
    if long[0] >= long[1] {
        return unsure("cannot be read");
    }
    let place = |s: f64| {
        let t = (thick[0] + thick[1]) / 2.0;
        [s * along[0] + t * across[0], s * along[1] + t * across[1]]
    };
    let middle = place((long[0] + long[1]) / 2.0);
    let flat_across = across[0].abs() < SHUT;
    let Some(e) = enclosure else {
        return if flat_across && looks_shut { Ok(None) } else { Err(shut_it("stands open and the enclosure has no body in 3D to shut it on")) };
    };
    if flat_across && middle[0] > e.min[0] && middle[0] < e.max[0] {
        return Ok(None);
    }
    // Each end of the door against each front corner; the way from the corner to the other one is where a shut door lies.
    let corners = [([e.min[0], e.min[1]], 0.0), ([e.max[0], e.min[1]], TAU / 2.0)];
    let ends = long.map(place);
    let pairs = ends.iter().flat_map(|end| corners.iter().map(move |(c, way)| (*end, *way, (end[0] - c[0]).hypot(end[1] - c[1]))));
    let Some((hinge, way, _)) = pairs.min_by(|a, b| a.2.total_cmp(&b.2)).filter(|p| p.2 <= HINGE_MM) else {
        return Err(shut_it("stands open and away from the enclosure"));
    };
    let now = (middle[1] - hinge[1]).atan2(middle[0] - hinge[0]);
    let angle = (way - now + TAU / 2.0).rem_euclid(TAU) - TAU / 2.0;
    let high = [body.block.min[2], body.block.max[2]];
    Ok((angle.abs() > SHUT).then_some(Open { hinge, angle, along, across, long, thick, high }))
}

impl Open {
    /// The side of the door that the part whose box is `b` is on, if it is on the door: the outside for one that stands out of that.
    pub(crate) fn carries(&self, b: &Block) -> Option<Side> {
        let centre = [(b.min[0] + b.max[0]) / 2.0, (b.min[1] + b.max[1]) / 2.0];
        let [w, d, _] = b.size();
        let half = (self.across[0].abs() * w + self.across[1].abs() * d) / 2.0;
        let (s, t, z) = (dot(centre, self.along), dot(centre, self.across), (b.min[2] + b.max[2]) / 2.0);
        let within = |v: f64, r: Mm| v >= r[0] && v <= r[1];
        let is_on = within(s, self.long) && within(z, self.high) && t - half <= self.thick[1] + REACH_MM && t + half >= self.thick[0] - REACH_MM;
        // What looks to the front with the door shut.
        let (sin, cos) = self.angle.sin_cos();
        let is_front_ahead = dot([-sin, -cos], self.across) > 0.0;
        let out = if is_front_ahead { t + half - self.thick[1] } else { self.thick[0] - (t - half) };
        is_on.then_some(if out > OUT_MM { Side::DoorOutside } else { Side::DoorInside })
    }
}
