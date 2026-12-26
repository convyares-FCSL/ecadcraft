//! Where each part of the panel goes in 3D: the enclosure's walls, the mounting plate, the door, every rail and
//! trunking run and one box per device, as axis-aligned boxes in SolidCraft's world millimetres.
//!
//! # Semantics
//! - **Axes.** World X is the plate's x (right) and world Z the plate's y (up), with the origin at the plate's
//!   bottom-left corner on its front face. The plate is 2 mm thick behind that face (world Y from 0 to 2);
//!   everything mounted on it stands out towards the door, at negative world Y. SolidCraft's front view looks
//!   along +Y, so it shows the plate as ECAD's panel layout page does.
//! - **The enclosure** is five 2 mm walls round the plate (back, left, right, top, bottom), its outside the
//!   exchange's `size`, with the plate and the door centred on its front; the door closes the front.
//! - **The door** is seen from outside in the exchange, x and y as the plate's: a door point (x, y) is at world
//!   X = x − (door width − plate width) / 2 and Z = y − (door height − plate height) / 2. A door device's body
//!   is on the door's inside, towards the plate.
//! - **Devices.** A box of the device's size (width along x, height along y, depth out of the face), turned 90
//!   or 270 degrees by swapping width and height. A device on a rail stands on the rail. A device with no size
//!   is a 50 mm cube and is flagged as a placeholder. A device not in panel yet goes in a row right of the
//!   enclosure, standing on the enclosure's floor line, 20 mm from it and from each other.
//!
//! - **Rails and trunking.** Each run is a part of its own, in one component for all runs of its face, with the name ECAD has for it
//!   (`Rail 2`).
//! - **Cut-outs** are holes in the plate or the door. A device's own cut-out is not made: the hole would stay behind when the
//!   device is moved.
//!
//! Excludes: running any SolidCraft command (`import`).

use crate::exchange::{Axis, Device, Exchange, Face, Location, RailProfile, Run, Shape, TrunkingStyle};

/// The plate's thickness, behind its front face.
pub const PLATE_MM: f64 = 2.0;
/// The enclosure's wall thickness.
pub const WALL_MM: f64 = 2.0;
/// The door's thickness.
pub const DOOR_MM: f64 = 2.0;
/// The side of the cube drawn for a device with no datasheet size.
pub const PLACEHOLDER_MM: f64 = 50.0;
/// The gap between the enclosure and the row of devices not in panel yet, and between those devices.
pub const ROW_GAP_MM: f64 = 20.0;
/// The words of a run's name, before its number.
const RAIL: &str = "Rail";
const TRUNKING: &str = "Trunking";

/// An axis-aligned box in world millimetres, named as its body.
#[derive(Debug, Clone, PartialEq)]
pub struct Block {
    pub name: String,
    pub min: [f64; 3],
    pub max: [f64; 3],
}

impl Block {
    fn new(name: impl Into<String>, min: [f64; 3], max: [f64; 3]) -> Block {
        let lo = [min[0].min(max[0]), min[1].min(max[1]), min[2].min(max[2])];
        let hi = [min[0].max(max[0]), min[1].max(max[1]), min[2].max(max[2])];
        Block { name: name.into(), min: lo, max: hi }
    }

    /// The box round `blocks`, named `name`; `None` round nothing.
    pub fn around<'a>(name: &str, blocks: impl Iterator<Item = &'a Block>) -> Option<Block> {
        blocks.fold(None, |all: Option<Block>, b| {
            let (min, max) = all.map_or((b.min, b.max), |a| (a.min, a.max));
            let low = [min[0].min(b.min[0]), min[1].min(b.min[1]), min[2].min(b.min[2])];
            let high = [max[0].max(b.max[0]), max[1].max(b.max[1]), max[2].max(b.max[2])];
            Some(Block { name: name.to_string(), min: low, max: high })
        })
    }

    /// Length (X), width (Y) and height (Z).
    pub fn size(&self) -> [f64; 3] {
        [self.max[0] - self.min[0], self.max[1] - self.min[1], self.max[2] - self.min[2]]
    }
}

/// What a component of the built panel is.
#[derive(Debug, Clone, PartialEq)]
pub enum Role {
    Enclosure,
    Plate,
    Door,
    /// What holds the rails and trunking runs of one face.
    Runs(Face),
    /// One rail or trunking run: its ECAD id, its face and its profile or style.
    Run {
        id: String,
        face: Face,
        run_type: &'static str,
    },
    /// One device: its ECAD id, its own location, the face it is on (`None`: not in panel yet), the turn its box was made at,
    /// whether that is a placeholder.
    Device {
        id: String,
        location: Location,
        face: Option<Face>,
        turn: u16,
        placeholder: bool,
    },
}

/// A hole to make in a face: its id in ECAD, its middle in the design's x and z, and its shape.
#[derive(Debug, Clone, PartialEq)]
pub struct Hole {
    pub id: String,
    pub at: [f64; 2],
    pub shape: Shape,
}

/// One component to make: its name, what it is, its boxes, the holes in them and its part number.
#[derive(Debug, Clone, PartialEq)]
pub struct Piece {
    pub name: String,
    pub role: Role,
    pub blocks: Vec<Block>,
    pub holes: Vec<Hole>,
    pub manufacturer_part_no: Option<String>,
}

/// The whole panel, in the order the components are made. A [`Role::Run`] goes into the [`Role::Runs`] before it.
#[derive(Debug, Clone, PartialEq)]
pub struct Plan {
    pub pieces: Vec<Piece>,
}

/// The fixed places of one enclosure: where its front, its door and its walls are.
#[derive(Debug, Clone, Copy)]
struct Frame {
    plate: [f64; 2],
    door: [f64; 2],
    size: [f64; 3],
    /// World Y of the enclosure's front (the door's outside face).
    front_y: f64,
}

impl Frame {
    fn of(x: &Exchange) -> Frame {
        let e = &x.enclosure;
        let depth = e.size[2].max(PLATE_MM + WALL_MM + DOOR_MM + 1.0);
        let size = [e.size[0].max(e.plate[0]), e.size[1].max(e.plate[1]), depth];
        Frame { plate: e.plate, door: e.door.unwrap_or(e.plate), size, front_y: PLATE_MM + WALL_MM - depth }
    }

    /// World X and Z of a point given in a face's millimetres.
    fn world_xz(&self, face: Face, at: [f64; 2]) -> [f64; 2] {
        match face {
            Face::Plate => at,
            Face::Door => {
                let o = door_offset(self.plate, self.door);
                [at[0] - o[0], at[1] - o[1]]
            }
        }
    }

    /// World Y where something mounted on `face` starts, and the direction it stands out in.
    fn base_y(&self, face: Face) -> (f64, f64) {
        match face {
            Face::Plate => (0.0, -1.0),
            Face::Door => (self.front_y + DOOR_MM, 1.0),
        }
    }

    /// World X and Z of the enclosure's outside, left-bottom and right-top.
    fn outside(&self) -> ([f64; 2], [f64; 2]) {
        let lo = [-(self.size[0] - self.plate[0]) / 2.0, -(self.size[1] - self.plate[1]) / 2.0];
        ([lo[0], lo[1]], [lo[0] + self.size[0], lo[1] + self.size[1]])
    }
}

/// How far the door's corner is from the plate's, in x and y: both are centred on the enclosure's front.
fn door_offset(plate: [f64; 2], door: [f64; 2]) -> [f64; 2] {
    [(door[0] - plate[0]) / 2.0, (door[1] - plate[1]) / 2.0]
}

/// The centre of `b` in the millimetres of `face`, on a panel with this plate and door: where a device's box stands
/// in 3D, given as the exchange gives a placement.
pub fn centre_on(face: Face, b: &Block, plate: [f64; 2], door: [f64; 2]) -> [f64; 2] {
    let c = [(b.min[0] + b.max[0]) / 2.0, (b.min[2] + b.max[2]) / 2.0];
    match face {
        Face::Plate => c,
        Face::Door => {
            let o = door_offset(plate, door);
            [c[0] + o[0], c[1] + o[1]]
        }
    }
}

/// The panel of `x`, as boxes.
pub fn plan(x: &Exchange) -> Plan {
    let f = Frame::of(x);
    let holes = |face: Face| -> Vec<Hole> {
        let on = x.cut_outs.iter().filter(|c| c.face == face);
        on.map(|c| Hole { id: c.id.clone(), at: f.world_xz(face, c.at), shape: c.shape }).collect()
    };
    let mut pieces = vec![enclosure(&f, x.enclosure.part.manufacturer_part_no.clone()), plate(&f, holes(Face::Plate))];
    if x.enclosure.door.is_some() {
        pieces.push(door(&f, holes(Face::Door)));
    }
    let named = run_names(&x.runs);
    for face in [Face::Plate, Face::Door] {
        let runs: Vec<&(String, &Run)> = named.iter().filter(|(_, r)| run_face(r) == face).collect();
        if !runs.is_empty() {
            let name = match face {
                Face::Plate => "Rails and trunking",
                Face::Door => "Door rails and trunking",
            };
            pieces.push(Piece { name: name.into(), role: Role::Runs(face), blocks: Vec::new(), holes: Vec::new(), manufacturer_part_no: None });
            pieces.extend(runs.iter().map(|(name, r)| run(&f, r, name)));
        }
    }
    let (outside_lo, outside_hi) = f.outside();
    let mut row_x = outside_hi[0] + ROW_GAP_MM;
    let floor = outside_lo[1];
    for d in &x.devices {
        let (w, h, depth, placeholder) = match d.size {
            Some([w, h, depth]) => (w, h, depth, false),
            None => (PLACEHOLDER_MM, PLACEHOLDER_MM, PLACEHOLDER_MM, true),
        };
        let (block, face) = match &d.placement {
            Some(p) => {
                let (w, h) = if p.turn % 180 == 90 { (h, w) } else { (w, h) };
                let c = f.world_xz(p.face, p.at);
                let (base, out) = f.base_y(p.face);
                let stand = rail_height(x, d);
                let y0 = base + out * stand;
                let y1 = y0 + out * depth;
                (Block::new(d.name(), [c[0] - w / 2.0, y0, c[1] - h / 2.0], [c[0] + w / 2.0, y1, c[1] + h / 2.0]), Some(p.face))
            }
            None => {
                let b = Block::new(d.name(), [row_x, -depth, floor], [row_x + w, 0.0, floor + h]);
                row_x += w + ROW_GAP_MM;
                (b, None)
            }
        };
        pieces.push(Piece {
            name: d.name().to_string(),
            role: Role::Device {
                id: d.id.clone(),
                location: d.location.clone(),
                face,
                turn: d.placement.as_ref().map_or(0, |p| p.turn),
                placeholder,
            },
            blocks: vec![block],
            holes: Vec::new(),
            manufacturer_part_no: d.part.manufacturer_part_no.clone(),
        });
    }
    Plan { pieces }
}

/// How far the device's body stands off its face: the height of the rail it is on, else nothing.
fn rail_height(x: &Exchange, d: &Device) -> f64 {
    match d.placement.as_ref().and_then(|p| p.rail.as_deref()).and_then(|id| x.run(id)) {
        Some(Run::Rail { profile, .. }) => profile.section().1,
        _ => 0.0,
    }
}

fn run_face(r: &Run) -> Face {
    match r {
        Run::Rail { face, .. } | Run::Trunking { face, .. } => *face,
    }
}

/// The word the exchange has for a rail's profile and a trunking's style.
fn run_type(r: &Run) -> &'static str {
    match r {
        Run::Rail { profile: RailProfile::Ts35x7_5, .. } => "ts35x7.5",
        Run::Rail { profile: RailProfile::Ts35x15, .. } => "ts35x15",
        Run::Rail { profile: RailProfile::Ts15, .. } => "ts15",
        Run::Trunking { style: TrunkingStyle::Slotted, .. } => "slotted",
        Run::Trunking { style: TrunkingStyle::Closed, .. } => "closed",
        Run::Trunking { style: TrunkingStyle::Tray, .. } => "tray",
    }
}

/// Each run with ECAD's name for it. ECAD lists them in the order of their numbers, and counts rails and trunking apart.
fn run_names(runs: &[Run]) -> Vec<(String, &Run)> {
    let (mut rails, mut trunking) = (0, 0);
    let named = runs.iter().map(|r| {
        let (word, n) = match r {
            Run::Rail { .. } => (RAIL, &mut rails),
            Run::Trunking { .. } => (TRUNKING, &mut trunking),
        };
        *n += 1;
        (format!("{word} {n}"), r)
    });
    named.collect()
}

/// Whether `name` is one the import gives a run, or what SolidCraft made of one for a copy (`Rail 1 (2)`).
pub(crate) fn is_run_name(name: &str) -> bool {
    let is_number = |n: &str| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit());
    let first = name.strip_suffix(')').and_then(|n| n.rsplit_once(" (")).filter(|(_, n)| is_number(n)).map_or(name, |(first, _)| first);
    first.rsplit_once(' ').is_some_and(|(word, n)| [RAIL, TRUNKING].contains(&word) && is_number(n))
}

fn run(f: &Frame, r: &Run, name: &str) -> Piece {
    let (face, from, length, axis, across, height) = match r {
        Run::Rail { face, from, length, axis, profile, .. } => {
            let (w, h) = profile.section();
            (*face, *from, *length, *axis, w, h)
        }
        Run::Trunking { face, from, length, axis, width, depth, .. } => (*face, *from, *length, *axis, *width, *depth),
    };
    let s = f.world_xz(face, from);
    let (base, out) = f.base_y(face);
    let (lo, hi) = match axis {
        Axis::Horizontal => ([s[0], s[1] - across / 2.0], [s[0] + length, s[1] + across / 2.0]),
        Axis::Vertical => ([s[0] - across / 2.0, s[1]], [s[0] + across / 2.0, s[1] + length]),
    };
    let part = match r {
        Run::Rail { part, .. } | Run::Trunking { part, .. } => part,
    };
    Piece {
        name: name.into(),
        role: Role::Run { id: r.id().to_string(), face, run_type: run_type(r) },
        blocks: vec![Block::new(name, [lo[0], base, lo[1]], [hi[0], base + out * height, hi[1]])],
        holes: Vec::new(),
        manufacturer_part_no: part.manufacturer_part_no.clone(),
    }
}

fn enclosure(f: &Frame, manufacturer_part_no: Option<String>) -> Piece {
    let (lo, hi) = f.outside();
    let back = PLATE_MM + WALL_MM;
    let front = f.front_y;
    let blocks = vec![
        Block::new("Enclosure back", [lo[0], PLATE_MM, lo[1]], [hi[0], back, hi[1]]),
        Block::new("Enclosure left", [lo[0], front, lo[1]], [lo[0] + WALL_MM, PLATE_MM, hi[1]]),
        Block::new("Enclosure right", [hi[0] - WALL_MM, front, lo[1]], [hi[0], PLATE_MM, hi[1]]),
        Block::new("Enclosure bottom", [lo[0] + WALL_MM, front, lo[1]], [hi[0] - WALL_MM, PLATE_MM, lo[1] + WALL_MM]),
        Block::new("Enclosure top", [lo[0] + WALL_MM, front, hi[1] - WALL_MM], [hi[0] - WALL_MM, PLATE_MM, hi[1]]),
    ];
    Piece { name: "Enclosure".into(), role: Role::Enclosure, blocks, holes: Vec::new(), manufacturer_part_no }
}

fn plate(f: &Frame, holes: Vec<Hole>) -> Piece {
    let b = Block::new("Mounting plate", [0.0, 0.0, 0.0], [f.plate[0], PLATE_MM, f.plate[1]]);
    Piece { name: "Mounting plate".into(), role: Role::Plate, blocks: vec![b], holes, manufacturer_part_no: None }
}

fn door(f: &Frame, holes: Vec<Hole>) -> Piece {
    let lo = f.world_xz(Face::Door, [0.0, 0.0]);
    let b = Block::new("Door", [lo[0], f.front_y, lo[1]], [lo[0] + f.door[0], f.front_y + DOOR_MM, lo[1] + f.door[1]]);
    Piece { name: "Door".into(), role: Role::Door, blocks: vec![b], holes, manufacturer_part_no: None }
}
