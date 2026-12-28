//! By which of its faces a device sits on a rail, and what of it is remembered for its part number.
//!
//! # Semantics
//! - A face is remembered by the number of its body in the device, its own number in that body, its place measured from the device's box,
//!   and where it looks. One model placed twice has the same of all four, wherever each stands and whatever its bodies are called.
//! - A remembered face counts only when the face of that number still lies there and looks there. Else the model is another, or stands
//!   turned another way, and the faces have to be picked again.
//! - It is kept in the plugin's own settings of the user, so it holds in every design. The part numbers used last are kept, as many as
//!   [`MOST_BYTES`] hold.
//!
//! Excludes: where the device goes (`put_on_rail`).

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::block::Block;
use crate::design::Placed;
use crate::panel_drawing::rounded;
use crate::{Error, Host};

/// Of the 64 KiB SolidCraft gives all settings of a plugin.
const MOST_BYTES: usize = 32_000;
/// How far a face may be from where it was, in millimetres, and how far off it may look.
const SAME_MM: f64 = 0.02;
const SAME_WAY: f64 = 1e-3;

/// One flat face of a device.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct Seated {
    body: usize,
    face: u64,
    /// Its middle, from the lower left front corner of the device's box.
    at: [f64; 3],
    looks: [f64; 3],
}

/// How a device sits on a rail. What was kept in another form is not read: a face lost from it would seat the device wrong without a word.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Seat {
    /// The face against the rail.
    pub(crate) seat: Seated,
    /// That on the rail's top edge and that on its bottom edge.
    pub(crate) top: Option<Seated>,
    pub(crate) bottom: Option<Seated>,
    pub(crate) height: f64,
    pub(crate) depth: f64,
}

/// A flat face as it is in the design now.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Flat {
    pub(crate) middle: [f64; 3],
    pub(crate) looks: [f64; 3],
}

/// The face `number` of `body`, or `None` when it is not there or not flat.
///
/// # Errors
/// `unsupported` for a body with more faces than a reply holds; whatever the command refuses.
fn face_of(host: &mut dyn Host, body: &Placed, number: u64) -> Result<Option<Flat>, Error> {
    if !body.counted.is_readable() {
        return Err(Error::Unsupported(format!("`{}` has too many faces to be read, so it cannot be put on a rail by one of them", body.block.name)));
    }
    let reply = host.run("model.faces", &json!({"body": body.counted.name}))?;
    let three = |v: &Value| Some([v[0].as_f64()?, v[1].as_f64()?, v[2].as_f64()?]);
    let face = reply["faces"].as_array().into_iter().flatten().find(|f| f["index"].as_u64() == Some(number));
    Ok(face.and_then(|f| Some(Flat { middle: three(&f["centroid"])?, looks: three(&f["plane_normal"])? })))
}

/// The face `number` of the body called `body`, one of `bodies` of the device whose box is `around`: how it is now, and to remember.
///
/// # Errors
/// As [`face_of`].
pub(crate) fn picked(host: &mut dyn Host, bodies: &[&Placed], around: &Block, body: &str, number: u64) -> Result<Option<(Flat, Seated)>, Error> {
    let Some((n, placed)) = bodies.iter().enumerate().find(|(_, b)| b.counted.name == body) else { return Ok(None) };
    let face = face_of(host, placed, number)?;
    Ok(face.map(|f| {
        let at = [0, 1, 2].map(|k| rounded(f.middle[k] - around.min[k]));
        (f, Seated { body: n, face: number, at, looks: f.looks })
    }))
}

impl Seated {
    /// This face on the device of `bodies` whose box is `around`, or `None` when it is not there as it was.
    ///
    /// # Errors
    /// As [`face_of`].
    pub(crate) fn find(&self, host: &mut dyn Host, bodies: &[&Placed], around: &Block) -> Result<Option<Flat>, Error> {
        let Some(body) = bodies.get(self.body) else { return Ok(None) };
        let is_same =
            |f: &Flat| (0..3).all(|k| (f.middle[k] - around.min[k] - self.at[k]).abs() <= SAME_MM && (f.looks[k] - self.looks[k]).abs() <= SAME_WAY);
        Ok(face_of(host, body, self.face)?.filter(is_same))
    }
}

/// All that is remembered, the part number used last first.
fn all(host: &mut dyn Host) -> Result<Vec<(String, Seat)>, Error> {
    Ok(host.seats()?.and_then(|v| serde_json::from_value(v).ok()).unwrap_or_default())
}

/// What is remembered for `part_number`.
///
/// # Errors
/// Whatever SolidCraft refuses.
pub(crate) fn of(host: &mut dyn Host, part_number: &str) -> Result<Option<Seat>, Error> {
    Ok(all(host)?.into_iter().find(|(p, _)| p == part_number).map(|(_, s)| s))
}

/// Remember `seat` for `part_number` in place of what was.
///
/// # Errors
/// Whatever SolidCraft refuses.
pub(crate) fn remember(host: &mut dyn Host, part_number: &str, seat: &Seat) -> Result<(), Error> {
    let mut kept = all(host)?;
    if kept.first().is_some_and(|(p, s)| p == part_number && s == seat) {
        return Ok(());
    }
    kept.retain(|(p, _)| p != part_number);
    kept.insert(0, (part_number.to_string(), seat.clone()));
    while kept.len() > 1 && json!(kept).to_string().len() > MOST_BYTES {
        kept.pop();
    }
    host.keep_seats(&json!(kept))
}
