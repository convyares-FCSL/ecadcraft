//! The panel's components as they are in the design now: which bodies belong to each, wherever a person nested,
//! copied or replaced them.
//!
//! # Semantics
//! - A component of the panel is one with a [`Role`]. Every body in it belongs to it, and so does every body
//!   in the components nested inside it, at any depth, up to the next component that has a role of its own.
//! - An enclosure, a door, a plate, a fitted plate, rails or trunking of another cabinet than the design's are none of this panel.
//! - A component placed more than once is one entry per placement, each with its own bodies. SolidCraft gives the
//!   bodies of a further placement the name `body (first:1/second:2)`, the placements from the design down.
//! - Every other body is **loose** ([`Design::loose`]): it belongs to nothing ECAD knows.
//!
//! - Each carries the location that is kept for it (`location`), the enclosure, the door and the plate their own.
//!
//! Excludes: where a device stands (`standing`).

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Value, json};

use crate::block::Block;
use crate::entries::MAX_COMMANDS;
use crate::facing::{self, NOT_TURNED, Rotation, Side};
use crate::location::{Location, Locations};
use crate::role::Role;
use crate::shape::Counted;
use crate::{Error, Host};

/// Most placements of components read from one design, and how deep they may nest.
const MAX_PLACEMENTS: usize = 100_000;
const MAX_DEPTH: usize = 64;
/// Bodies measured by one command: its reply for all of a large design would pass SolidCraft's limit.
const MEASURED_AT_ONCE: usize = 500;
/// Bodies named by one command.
const NAMED_AT_ONCE: usize = 5_000;
/// Farther from the origin than any body, and less than the 1e9 from which on SolidCraft takes no number.
const EVERYWHERE_MM: f64 = 1e8;

/// One body as it stands in the world.
#[derive(Debug, Clone)]
pub(crate) struct Body {
    /// Its name in its component.
    name: String,
    /// Its box, named as its body.
    pub(crate) block: Block,
    /// Its component's placement: the ids of the occurrences from the design down to it.
    pub(crate) path: Vec<Value>,
    /// Whether it is a plain box: six flat faces.
    plain: bool,
    /// Its name among all bodies of the design, and what was counted of it.
    pub(crate) counted: Counted,
}

/// One body of the design, of the panel or not.
#[derive(Debug, Clone)]
pub(crate) struct Placed {
    pub(crate) block: Block,
    pub(crate) counted: Counted,
    pub(crate) path: Vec<Value>,
    /// The component of the panel it belongs to, by its place in the list of them.
    pub(crate) owner: Option<usize>,
    /// Without one, the outermost component it lies in that holds nothing of the panel: its placement, its id and its name.
    pub(crate) top: Option<(Vec<Value>, i64, String)>,
}

/// Where one body of the design belongs, before anything is measured.
#[derive(Debug, Clone)]
pub(crate) struct Place {
    /// Its name in its component, and its name among all bodies of the design.
    name: String,
    pub(crate) full: String,
    path: Vec<Value>,
    /// As in [`Placed`].
    pub(crate) owner: Option<usize>,
    pub(crate) top: Option<(Vec<Value>, i64, String)>,
}

/// Which bodies are to be measured, by their names in the design, from the components of the panel, without their bodies, and every body's place.
pub(crate) type Choose<'a> = &'a dyn Fn(&[Built], &[Place]) -> Vec<String>;

/// One placed component of the panel.
#[derive(Debug, Clone)]
pub(crate) struct Built {
    pub(crate) name: String,
    pub(crate) role: Role,
    /// The ECAD id it carries, for a device or a fitted plate ([`Role::id_property`]).
    pub(crate) device: Option<String>,
    pub(crate) manufacturer_part_no: Option<String>,
    pub(crate) says: Says,
    /// Where it is located, as kept.
    pub(crate) location: Location,
    /// How it stands turned to the cabinet's directions.
    pub(crate) rotation: Rotation,
    /// Its placement: the ids of the occurrences from the design down to it.
    pub(crate) path: Vec<Value>,
    pub(crate) bodies: Vec<Body>,
}

/// What else a component's properties say.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Says {
    /// How it is drawn for ECAD, as the person chose.
    pub(crate) drawn: Option<String>,
    /// The turn ECAD had it at when it was assigned, in degrees.
    pub(crate) turn: u16,
    /// How a device stood in the design when it was assigned, or the mounting plate, against which the others' turns are counted. As the design
    /// is read it is turned as the cabinet has been since, in the cabinet's directions.
    pub(crate) base: Option<Rotation>,
}

/// The turn of the whole cabinet whose plate stands at `now` and stood at `base` when it was assigned.
pub(crate) fn cabinet_turn(now: &Rotation, base: &Rotation) -> Rotation {
    facing::after(now, &facing::back(base))
}

/// `r` as the text a property holds.
pub(crate) fn rotation_text(r: &Rotation) -> String {
    r.iter().flatten().map(|v| format!("{}", (v * 1e9).round() / 1e9)).collect::<Vec<_>>().join(" ")
}

pub(crate) fn rotation_of(text: &str) -> Option<Rotation> {
    let v: Vec<f64> = text.split(' ').map(str::parse).collect::<Result<_, _>>().ok()?;
    let [a, b, c, d, e, f, g, h, i] = v.as_slice() else { return None };
    Some([[*a, *b, *c], [*d, *e, *f], [*g, *h, *i]])
}

/// The turn of one placement as `component.list` gives it: none for one that is not turned.
pub(crate) fn placement_of(occurrence: &Value) -> Rotation {
    let column = |k: usize| Some([0, 1, 2].map(|i| occurrence["transform"][k][i].as_f64()));
    let whole = |c: Option<[Option<f64>; 3]>| c.and_then(|[x, y, z]| Some([x?, y?, z?]));
    match (whole(column(0)), whole(column(1)), whole(column(2))) {
        (Some(a), Some(b), Some(c)) => [a, b, c],
        _ => NOT_TURNED,
    }
}

impl Body {
    /// Whether it is a box standing square to the design, whose bounding box is therefore all there is to say of it.
    pub(crate) fn is_block(&self) -> bool {
        let [x, y, z] = self.block.size();
        self.plain && (x * y * z - self.counted.volume).abs() <= 1e-6 * self.counted.volume
    }

    pub(crate) fn name(&self) -> &str {
        &self.name
    }
}

/// The design as one run reads it.
pub(crate) struct Design {
    /// Every placed component of the panel, in the design's order, with its bodies where they are now.
    pub(crate) built: Vec<Built>,
    /// The box round every body there is.
    pub(crate) all: Option<Block>,
    /// The component that is active.
    pub(crate) active: i64,
    /// The names of the parts that belong to nothing ECAD knows and have a body: each the outermost component that holds nothing of the
    /// panel, or the body when it is in none.
    pub(crate) loose: Vec<String>,
    /// Every body there is, or that was chosen to be measured, in the design's order.
    pub(crate) bodies: Vec<Placed>,
    /// The occurrences that are grounded.
    pub(crate) grounded: BTreeSet<i64>,
}

impl Built {
    /// The box round everything it holds, or `None` with no body.
    pub(crate) fn block(&self) -> Option<Block> {
        Block::around(&self.name, self.bodies.iter().map(|b| &b.block))
    }

    /// Take the boxes measured anew.
    pub(crate) fn measured(&mut self, world: &World) {
        for b in &mut self.bodies {
            if let Some(m) = world.get(&b.counted.name) {
                b.block = Block { name: b.block.name.clone(), ..m.block.clone() };
                b.counted = m.counted.clone();
            }
        }
    }

    /// Whether it is seen from outside the cabinet: the door, the enclosure, and what is located on the outside of one of them.
    pub(crate) fn is_outside(&self) -> bool {
        match self.role {
            Role::Door | Role::Enclosure => true,
            Role::Plate => false,
            Role::Device | Role::Rails | Role::Trunking | Role::FittedPlate => self.location.side.is_outside(),
        }
    }

    /// Whether this component is placed inside `other`.
    pub(crate) fn is_inside(&self, other: &Built) -> bool {
        self.path.len() > other.path.len() && self.path.starts_with(&other.path)
    }
}

/// What a component of the design says it is.
struct Tagged {
    role: Role,
    device: Option<String>,
    manufacturer_part_no: Option<String>,
    says: Says,
    location: Location,
}

/// One placement still to be walked: its component, the way to it and the panel component that holds it.
struct Step {
    component: i64,
    path: Vec<Value>,
    names: Vec<String>,
    /// The components on that way, itself the last.
    within: Vec<i64>,
    owner: Option<usize>,
    rotation: Rotation,
}

/// One body as `inspect.measure` gives it.
pub(crate) struct Measured {
    pub(crate) block: Block,
    plain: bool,
    counted: Counted,
}

/// Every body measured, by its name in the design.
pub(crate) type World = BTreeMap<String, Measured>;

/// The name of every body of the design. No volume is worked out for it, but the boxes are: SolidCraft keeps them, and the first joint made needs that of
/// every body and would work them out one after the other, which takes it four times as long.
fn names(host: &mut dyn Host) -> Result<BTreeSet<String>, Error> {
    let [min, max] = [[-EVERYWHERE_MM; 3], [EVERYWHERE_MM; 3]];
    match named(host, &json!({"names_only": true, "within": {"min": min, "max": max}})) {
        // It refuses to when one body has no box.
        Err(Error::Command { .. }) => named(host, &json!({"names_only": true})),
        all => all,
    }
}

/// The names that `inspect.measure` lists for `args`.
fn named(host: &mut dyn Host, args: &Value) -> Result<BTreeSet<String>, Error> {
    let mut all = BTreeSet::new();
    let mut offset = 0;
    loop {
        let mut page = args.clone();
        (page["limit"], page["offset"]) = (json!(NAMED_AT_ONCE), json!(offset));
        let listed = host.run("inspect.measure", &page)?;
        offset += NAMED_AT_ONCE;
        all.extend(crate::listed(&listed, "inspect.measure", "bodies")?.iter().filter_map(|b| b["name"].as_str()).map(str::to_string));
        if listed["truncated"] != true {
            return Ok(all);
        }
    }
}

/// Measure `bodies`, or with none given every body of the design. SolidCraft works out the volume of each, which for a design of makers' models
/// takes seconds the first time.
///
/// # Errors
/// Whatever the command refuses.
pub(crate) fn measure(host: &mut dyn Host, bodies: Option<&[String]>) -> Result<World, Error> {
    let mut world = World::new();
    // SolidCraft takes an empty list for all.
    if bodies.is_some_and(<[String]>::is_empty) {
        return Ok(world);
    }
    let mut offset = 0;
    loop {
        let mut args = json!({"limit": MEASURED_AT_ONCE, "offset": offset});
        if let Some(names) = bodies {
            args["bodies"] = json!(names);
        }
        let measured = host.run("inspect.measure", &args)?;
        offset += MEASURED_AT_ONCE;
        for b in crate::listed(&measured, "inspect.measure", "bodies")? {
            let Some((name, block)) = b["name"].as_str().and_then(|n| Some((n, box_of(n, &b["bbox"])?))) else { continue };
            let count = |key: &str| b["kernel"][key].as_u64().or(b[key].as_u64()).unwrap_or(0);
            let of = |v: &Value| v.as_f64().unwrap_or(0.0);
            let counted = Counted {
                name: name.to_string(),
                faces: count("faces"),
                edges: count("edges"),
                volume: of(&b["volume_mm3"]),
                area: of(&b["area_mm2"]),
                centre: [0, 1, 2].map(|k| of(&b["center_of_mass"][k])),
            };
            let plain = b["faces"].as_u64() == Some(6) && b["face_types"]["plane"].as_u64() == Some(6);
            world.insert(name.to_string(), Measured { block, plain, counted });
        }
        if measured["truncated"] != true {
            return Ok(world);
        }
    }
}

fn box_of(name: &str, v: &Value) -> Option<Block> {
    let p = |v: &Value| -> Option<[f64; 3]> { Some([v.get(0)?.as_f64()?, v.get(1)?.as_f64()?, v.get(2)?.as_f64()?]) };
    Some(Block { name: name.to_string(), min: p(&v["min"])?, max: p(&v["max"])? })
}

/// The design's panel, of the enclosure `enclosure` in ECAD, whose devices are located as `locations` has them.
///
/// # Errors
/// `unsupported` for a design with more components than one run may ask about, or placed too often or too deep;
/// `cancelled`; whatever a command refuses.
pub(crate) fn read(host: &mut dyn Host, enclosure: &str, locations: &Locations) -> Result<Design, Error> {
    read_with(host, enclosure, locations, None, None)
}

/// What `component.metadata` says of each component, by its id. One that is not in it says nothing.
pub(crate) type Said = BTreeMap<i64, Value>;

/// As [`read`], with what the components say when that was asked for already, as it takes a command for each of them; and of only the bodies that `choose`
/// names, when it is given.
///
/// # Errors
/// As [`read`].
pub(crate) fn read_with(
    host: &mut dyn Host, enclosure: &str, locations: &Locations, said: Option<&Said>, choose: Option<Choose>,
) -> Result<Design, Error> {
    let list = host.run("component.list", &json!({"bodies": true}))?;
    let comps: Vec<(i64, &Value)> =
        crate::listed(&list, "component.list", "components")?.iter().filter_map(|c| Some((c["id"].as_i64()?, c))).collect();
    if comps.len() + 16 > MAX_COMMANDS {
        return Err(Error::Unsupported(format!(
            "this design has {} components and one run of the plugin may make {MAX_COMMANDS} commands",
            comps.len()
        )));
    }
    let mut tagged: BTreeMap<i64, Tagged> = BTreeMap::new();
    // What is placed in each component: the occurrence's id and name, and the component it places.
    let mut placed_in: BTreeMap<i64, Vec<(&Value, String, i64)>> = BTreeMap::new();
    for (id, c) in comps.iter().filter(|(id, _)| *id != 0) {
        if host.cancelled() {
            return Err(Error::Cancelled);
        }
        let occurrences = c["occurrences"].as_array().map(Vec::as_slice).unwrap_or_default();
        if occurrences.is_empty() {
            continue;
        }
        for o in occurrences {
            let parent = o["parent"].as_i64().unwrap_or(0);
            placed_in.entry(parent).or_default().push((o, o["name"].as_str().unwrap_or_default().to_string(), *id));
        }
        let meta = match said {
            Some(said) => said.get(id).cloned().unwrap_or_default(),
            None => host.run("component.metadata", &json!({"component": id}))?,
        };
        let props = &meta["properties"];
        let role = Role::of(props["ecad.role"].as_str());
        let is_other = |r: &Role| *r != Role::Device && props["ecad.enclosure"] != enclosure;
        if let Some(role) = role.filter(|r| !is_other(r)) {
            let says = Says {
                drawn: props["ecad.drawn"].as_str().map(str::to_string),
                turn: props["ecad.turn"].as_str().and_then(|s| s.parse().ok()).filter(|t: &u16| *t < 360 && t.is_multiple_of(90)).unwrap_or(0),
                base: props["ecad.base"].as_str().and_then(rotation_of),
            };
            let device = role.id_property().and_then(|key| props[key].as_str()).map(str::to_string);
            let location = match role {
                Role::Device | Role::FittedPlate => device.as_deref().map_or(Location::PLATE, |id| locations.at(id)),
                Role::Door => Location { side: Side::DoorOutside, ..Location::PLATE },
                Role::Rails | Role::Trunking => Location::of_properties(props),
                Role::Plate | Role::Enclosure => Location::PLATE,
            };
            tagged.insert(
                *id,
                Tagged {
                    role,
                    device,
                    manufacturer_part_no: meta["part_number"].as_str().filter(|s| !s.trim().is_empty()).map(str::to_string),
                    says,
                    location,
                },
            );
        }
    }

    let mut world = World::new();
    let there = if choose.is_some() {
        names(host)?
    } else {
        world = measure(host, None)?;
        world.keys().cloned().collect()
    };

    // Every component that something of the panel lies in.
    let mut holding: BTreeSet<i64> = BTreeSet::new();
    let mut inner: Vec<i64> = tagged.keys().copied().collect();
    while let Some(id) = inner.pop() {
        for (parent, of) in &placed_in {
            if of.iter().any(|(_, _, placed)| *placed == id) && holding.insert(*parent) {
                inner.push(*parent);
            }
        }
    }

    let by_id: BTreeMap<i64, &Value> = comps.iter().copied().collect();
    let mut built: Vec<Built> = Vec::new();
    let mut loose: Vec<(Vec<Value>, String)> = Vec::new();
    let mut places: Vec<Place> = Vec::new();
    let grounded = placed_in.values().flatten().filter(|(o, ..)| o["grounded"] == true).filter_map(|(o, ..)| o["id"].as_i64()).collect();
    let mut first_placement: BTreeSet<&str> = BTreeSet::new();
    let mut steps = vec![Step { component: 0, path: Vec::new(), names: Vec::new(), within: Vec::new(), owner: None, rotation: NOT_TURNED }];
    let mut walked = 0usize;
    while let Some(step) = steps.pop() {
        walked += 1;
        if walked > MAX_PLACEMENTS || step.path.len() > MAX_DEPTH {
            return Err(Error::Unsupported(format!(
                "this design places components more than {MAX_PLACEMENTS} times or more than {MAX_DEPTH} deep: simplify the models in it"
            )));
        }
        let mut owner = step.owner;
        let component = by_id.get(&step.component).copied().unwrap_or(&Value::Null);
        let own = tagged.get(&step.component);
        if let Some(t) = own {
            owner = Some(built.len());
            built.push(Built {
                name: component["name"].as_str().unwrap_or_default().to_string(),
                role: t.role,
                device: t.device.clone(),
                manufacturer_part_no: t.manufacturer_part_no.clone(),
                says: t.says.clone(),
                location: t.location,
                rotation: step.rotation,
                path: step.path.clone(),
                bodies: Vec::new(),
            });
        }
        for name in component["bodies"].as_array().into_iter().flatten().filter_map(Value::as_str) {
            let further = format!("{name} ({})", step.names.join("/"));
            // One placement of each body goes by its plain name.
            let full = if there.contains(&further) {
                further
            } else if first_placement.insert(name) && there.contains(name) {
                name.to_string()
            } else {
                continue;
            };
            let mut body = Place { name: name.to_string(), full, path: step.path.clone(), owner, top: None };
            if owner.is_none() {
                // Of a model that is no part of the panel, its outermost component is named, once.
                let top = step.within.iter().position(|id| !holding.contains(id));
                let id = top.and_then(|i| step.within.get(i));
                let named = id.and_then(|id| by_id.get(id)).and_then(|c| c["name"].as_str()).unwrap_or(name);
                let way: Vec<Value> = top.map(|i| step.path.iter().take(i + 1).cloned().collect()).unwrap_or_default();
                body.top = id.map(|id| (way.clone(), *id, named.to_string()));
                if way.is_empty() || !loose.iter().any(|(w, _)| *w == way) {
                    loose.push((way, named.to_string()));
                }
            }
            places.push(body);
        }
        // Last in, first out: pushed in reverse to walk them in the design's order.
        for (placed, name, inner) in placed_in.get(&step.component).into_iter().flatten().rev() {
            let mut path = step.path.clone();
            path.push(placed["id"].clone());
            let mut names = step.names.clone();
            names.push(name.clone());
            let rotation = facing::after(&step.rotation, &placement_of(placed));
            let within = step.within.iter().copied().chain([*inner]).collect();
            steps.push(Step { component: *inner, path, names, within, owner, rotation });
        }
    }
    if let Some(choose) = choose {
        world = measure(host, Some(&choose(&built, &places)))?;
    }
    // How the cabinet was turned since its plate was assigned: the parts turned with it, which is no turn of their own.
    let plate = built.iter().find(|c| c.role == Role::Plate).and_then(|c| Some(cabinet_turn(&c.rotation, c.says.base.as_ref()?)));
    let (frame, since) = (host.frame(), plate.unwrap_or(NOT_TURNED));
    for c in &mut built {
        c.rotation = frame.turned(&c.rotation);
        c.says.base = Some(frame.turned(&facing::after(&since, &c.says.base.unwrap_or(NOT_TURNED))));
    }
    let mut bodies: Vec<Placed> = Vec::new();
    for p in places {
        let Some(found) = world.get(&p.full) else { continue };
        if let Some(holder) = p.owner.and_then(|i| built.get_mut(i)) {
            holder.bodies.push(Body {
                block: Block { name: p.name.clone(), ..found.block.clone() },
                name: p.name,
                path: p.path.clone(),
                plain: found.plain,
                counted: found.counted.clone(),
            });
        }
        bodies.push(Placed { block: found.block.clone(), counted: found.counted.clone(), path: p.path, owner: p.owner, top: p.top });
    }
    Ok(Design {
        built,
        all: Block::around("all", world.values().map(|m| &m.block)),
        active: list["active"].as_i64().unwrap_or(0),
        loose: loose.into_iter().map(|(_, name)| name).collect(),
        bodies,
        grounded,
    })
}
