//! The rails and trunking as they stand in the design now, and the names of the rails.
//!
//! # Semantics
//! - They are what lies in the folders for them (`role`): each body drawn there, and each model placed there whatever it is made of. A
//!   body inside another, as the lid of a trunking, is a piece of that.
//! - A rail is known by its section: 35 or 15 mm wide and no deeper than the deepest rail there is. All else is trunking.
//! - **Rails are named as ECADCraft names them**, so that `Rail 1` is the same rail in both: those of the plate before those of the
//!   door, then from top to bottom by their upper edge, then from left to right by their left edge, and by id where two are at one place.
//!   The places compared are those `export` writes, rounded as it rounds them.
//! - A rail on neither face is not exported and has no name. While the face its folder is for is not assigned, or cannot be measured from, the
//!   rails in it are taken to be on it.
//!
//! Excludes: the devices (`links`) and what the file says of a run (`export`).

use std::collections::BTreeMap;

use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::block::Block;
use crate::design::{Body, Built};
use crate::exchange::Face;
use crate::facing::{Flat, Rotation, Side};
use crate::panel_drawing::rounded;
use crate::role::Role;
use crate::standing::{self, REACH_MM, Sheet};

/// How far a rail's section may be from its profile's.
const SECTION_MM: f64 = 1.0;
/// The deepest a rail is.
const DEEPEST_MM: f64 = 16.0;
/// The profiles: the word the file has, the width and the depth.
const PROFILES: [(&str, f64, f64); 3] = [("ts35x7.5", 35.0, 7.5), ("ts35x15", 35.0, 15.0), ("ts15", 15.0, 5.5)];

/// One rail or trunking run.
#[derive(Debug, Clone)]
pub(crate) struct Run {
    pub(crate) id: String,
    /// The name of its first body, as a person sees it.
    pub(crate) called: String,
    pub(crate) side: Side,
    /// Whether it stands square at that face; else it is not exported.
    pub(crate) is_on_face: bool,
    is_square: bool,
    /// Its box in the design, and on its face.
    pub(crate) block: Block,
    pub(crate) flat: Flat,
    pub(crate) horizontal: bool,
    pub(crate) is_rail: bool,
    /// Its profile, when it is one that is known.
    pub(crate) word: Option<&'static str>,
    /// Its bodies, by their names in the design.
    pub(crate) bodies: Vec<String>,
    /// The placement of the folder it is in.
    pub(crate) folder: Vec<Value>,
    /// The placement that holds it: the folder's, or that of the model it is.
    pub(crate) holder: Vec<Value>,
}

/// Whether what is turned by `r` stands square to the design.
pub(crate) fn is_square(r: &Rotation) -> bool {
    r.iter().flatten().all(|v| v.abs() < 1e-6 || (v.abs() - 1.0).abs() < 1e-6)
}

pub(crate) fn side_of(face: Face) -> Side {
    match face {
        Face::Plate => Side::Plate,
        Face::Door => Side::Door,
    }
}

/// The rails and trunking of the enclosure `enclosure`.
pub(crate) fn runs_in(enclosure: &str, built: &[Built], plate: &Sheet, door: &Sheet) -> Vec<Run> {
    let mut runs = Vec::new();
    let id_from = |of: [&str; 2]| {
        let hash = Sha256::digest([enclosure, of[0], of[1]].join("\n").as_bytes());
        format!("pni-{}", hash.iter().take(16).map(|b| format!("{b:02x}")).collect::<String>())
    };
    for c in built {
        let Role::Runs(folder) = c.role else { continue };
        // A model placed here is one run whatever it is made of; a body drawn here is one by itself.
        let mut groups: BTreeMap<String, Vec<&Body>> = BTreeMap::new();
        for b in &c.bodies {
            let key = b.path.get(c.path.len()).map_or_else(|| format!("body {}", b.name()), |o| format!("placement {o}"));
            groups.entry(key).or_default().push(b);
        }
        let boxes: Vec<(String, Vec<&Body>, Block)> = (groups.into_iter())
            .filter_map(|(key, of)| {
                let around = Block::around(of.first()?.name(), of.iter().map(|b| &b.block))?;
                Some((key, of, around))
            })
            .collect();
        let within = |a: &Block, b: &Block| (0..3).all(|k| a.min[k] >= b.min[k] - 0.02 && a.max[k] <= b.max[k] + 0.02);
        for (i, (key, of, b)) in boxes.iter().enumerate() {
            // A lid or a base inside another is a piece of that.
            if boxes.iter().enumerate().any(|(j, (_, _, o))| i != j && within(b, o) && (j < i || !within(o, b))) {
                continue;
            }
            let on = standing::faces_of(b, plate, door);
            let face = on.iter().find(|f| **f == folder).or(on.first());
            let is_square = is_square(&c.rotation);
            let side = side_of(*face.unwrap_or(&folder));
            let flat = side.flat_box(b);
            let [w, h, depth] = flat.size();
            let (width, horizontal) = if w >= h { (h, true) } else { (w, false) };
            let near = |a: f64, b: f64| (a - b).abs() <= SECTION_MM;
            let is_rail = PROFILES.iter().any(|(_, w, _)| near(width, *w)) && depth <= DEEPEST_MM;
            let word = PROFILES.iter().find(|(_, w, d)| is_rail && near(width, *w) && near(depth, *d)).map(|(word, _, _)| *word);
            runs.push(Run {
                id: id_from([&json!(c.path).to_string(), key]),
                called: b.name.clone(),
                side,
                is_on_face: face.is_some() && is_square,
                is_square,
                block: b.clone(),
                flat,
                horizontal,
                is_rail,
                word,
                bodies: of.iter().map(|b| b.counted.name.clone()).collect(),
                folder: c.path.clone(),
                holder: of.first().map(|b| b.path.iter().take(c.path.len() + 1).cloned().collect()).unwrap_or_default(),
            });
        }
    }
    runs
}

impl Run {
    /// How long, how wide and how deep it is.
    pub(crate) fn sizes(&self) -> [f64; 3] {
        let [w, h, depth] = self.flat.size();
        if self.horizontal { [w, h, depth] } else { [h, w, depth] }
    }

    /// Whether a part at `flat`, on the same face, stands on this rail: it is under the part's middle, and the part's back is no further from it
    /// than the reach of a face. How far the part's middle is off the rail's then.
    pub(crate) fn carries(&self, flat: &Flat) -> Option<f64> {
        let (along, across) = if self.horizontal { (0, 1) } else { (1, 0) };
        let (centre, line) = (flat.centre(), self.flat.centre()[across]);
        let is_along = centre[along] >= self.flat.min[along] && centre[along] <= self.flat.max[along];
        let covers = line >= flat.min[across] && line <= flat.max[across];
        // On the door's inside a part stands out backwards.
        let clear = (flat.min[2] - self.flat.max[2]).max(self.flat.min[2] - flat.max[2]);
        (self.is_rail && is_along && covers && clear <= REACH_MM).then_some((line - centre[across]).abs())
    }

    /// Its upper edge, downwards, and its left edge on a face whose corner is at `corner`, as ECADCraft has them from the file.
    fn place(&self, corner: [f64; 2]) -> [f64; 2] {
        let [x, y] = [0, 1].map(|k| self.flat.min[k] - corner[k]);
        let [length, width, _] = self.sizes();
        let half = self.word.and_then(|word| PROFILES.iter().find(|(w, ..)| *w == word)).map_or(rounded(width), |(_, w, _)| *w) / 2.0;
        if self.horizontal {
            [-(rounded(y + width / 2.0) + half), rounded(x)]
        } else {
            [-(rounded(y) + rounded(length)), rounded(x + width / 2.0) - half]
        }
    }
}

/// A rail with its number.
#[derive(Debug, Clone)]
pub(crate) struct Rail {
    /// `Rail 1`.
    pub(crate) name: String,
    pub(crate) run: Run,
}

impl Rail {
    pub(crate) fn is_on_door(&self) -> bool {
        self.run.side == Side::Door
    }

    /// Its profile, such as `35 × 7.5`, as it is called or else as it measures.
    pub(crate) fn profile(&self) -> String {
        let [_, width, depth] = self.run.sizes();
        let known = self.run.word.and_then(|word| PROFILES.iter().find(|(w, ..)| *w == word));
        let (w, d) = known.map_or_else(|| (tenth(width), tenth(depth)), |(_, w, d)| (*w, *d));
        format!("{w} \u{d7} {d}")
    }

    pub(crate) fn length(&self) -> f64 {
        let [length, ..] = self.run.sizes();
        tenth(length)
    }
}

/// `v` to a tenth of a millimetre, for a person.
fn tenth(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

/// The rails of the enclosure `enclosure`, by their numbers.
pub(crate) fn rails(enclosure: &str, built: &[Built], plate: &Sheet, door: &Sheet) -> Vec<Rail> {
    let sheet = |side: Side| if side == Side::Door { door } else { plate };
    let mut found: Vec<([f64; 2], Run)> = (runs_in(enclosure, built, plate, door).into_iter())
        .filter(|r| r.is_rail && (r.is_on_face || r.is_square && sheet(r.side).block().is_none()))
        .map(|r| {
            let corner = sheet(r.side).block().map_or([0.0; 2], |b| {
                let [x, y, _] = r.side.flat_box(b).min;
                [x, y]
            });
            (r.place(corner), r)
        })
        .collect();
    found.sort_by(|(a, r), (b, q)| {
        let on_door = |r: &Run| r.side == Side::Door;
        (on_door(r).cmp(&on_door(q))).then(a[0].total_cmp(&b[0])).then(a[1].total_cmp(&b[1])).then_with(|| r.id.cmp(&q.id))
    });
    found.into_iter().enumerate().map(|(i, (_, run))| Rail { name: format!("Rail {}", i + 1), run }).collect()
}
