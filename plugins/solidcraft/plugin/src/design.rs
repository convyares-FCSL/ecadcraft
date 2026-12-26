//! The panel's components as they are in the design now: which bodies belong to each, wherever a person nested,
//! copied or replaced them.
//!
//! # Semantics
//! - A component of the panel is one that carries `ecad.role`. Every body in it belongs to it, and so does every body
//!   in the components nested inside it, at any depth, up to the next component that carries a role of its own.
//!   A maker's model inserted into `-G1` is therefore `-G1`.
//! - A component placed more than once is one entry per placement, each with its own bodies. SolidCraft gives the
//!   bodies of a further placement the name `body (first:1/second:2)`, the placements from the design down.
//! - The import's box for a device is a stand-in for its model: when the device holds any other body, the box
//!   ([`Built::set_box_aside`]) is left out, so the outline and the picture are the model's. It is known by the name
//!   the import gave it and by still being a plain box, whatever its size; a box a model was joined to is the model.
//!
//! - Every other body is **loose** ([`Design::loose`]): it belongs to nothing ECAD knows.
//! - The outline's component and the two in it (`outline`) carry a role of their own, so nothing in them is ever read as
//!   the panel's, wherever the component is and whether it is suppressed or not.
//!
//! Excludes: which face a device is on (`standing`).

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Value, json};

use crate::drawing_map::Home;
use crate::entries::MAX_COMMANDS;
use crate::exchange::Location;
use crate::facing::{self, NOT_TURNED, Rotation};
use crate::layout::{Block, PLACEHOLDER_MM};
use crate::shape::Counted;
use crate::{Error, Host};

/// Most placements of components read from one design, and how deep they may nest.
const MAX_PLACEMENTS: usize = 100_000;
const MAX_DEPTH: usize = 64;
/// Bodies measured by one command: its reply for all of a large design would pass SolidCraft's limit.
const MEASURED_AT_ONCE: usize = 500;

/// One body as it stands in the world.
#[derive(Debug, Clone)]
pub(crate) struct Body {
    /// Its name in its component.
    name: String,
    /// Its box, named as its body.
    pub(crate) block: Block,
    /// Whether it lies in the panel component itself, not in one nested in it.
    direct: bool,
    /// Its component's placement: the ids of the occurrences from the design down to it.
    pub(crate) path: Vec<Value>,
    /// Whether it is a plain box: six flat faces.
    plain: bool,
    /// Its name among all bodies of the design, and what was counted of it.
    pub(crate) counted: Counted,
}

/// One placed component of the panel.
#[derive(Debug, Clone)]
pub(crate) struct Built {
    pub(crate) name: String,
    pub(crate) component: i64,
    pub(crate) role: String,
    /// The ECAD id it carries, for a device.
    pub(crate) device: Option<String>,
    /// The enclosure and location it carries, for a device.
    pub(crate) home: Option<Home>,
    pub(crate) manufacturer_part_no: Option<String>,
    pub(crate) says: Says,
    /// How it stands turned in the design.
    pub(crate) rotation: Rotation,
    /// Its placement: the ids of the occurrences from the design down to it.
    pub(crate) path: Vec<Value>,
    pub(crate) bodies: Vec<Body>,
    /// The import's box, when a model stands in its place: the body's name.
    pub(crate) set_aside: Option<String>,
}

/// What else a component's properties say.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Says {
    /// The run it is, and the component the import made for that run: a copy says the same and is another component.
    pub(crate) run: Option<(String, i64)>,
    /// The rail's profile or the trunking's style.
    pub(crate) run_type: Option<String>,
    /// Whether the import made its box as a stand-in, with no real size.
    pub(crate) is_placeholder: bool,
    /// How it is drawn for ECAD, as the person chose.
    pub(crate) drawn: Option<String>,
    /// The turn it was made at, or ECAD had it at when it was linked by hand, in degrees.
    pub(crate) turn: u16,
    /// How it stood in the design when it was linked to its device.
    pub(crate) base: Option<Rotation>,
    /// Where the import put it: a face's word, or that it is not in the panel.
    pub(crate) face: Option<String>,
    /// The feature that makes the import's box, and the sides it was given.
    pub(crate) made: Option<(i64, [f64; 3])>,
}

/// The feature that makes a box and its sides, as the text a property holds.
pub(crate) fn box_text(feature: i64, [x, y, z]: [f64; 3]) -> String {
    format!("{feature} {x} {y} {z}")
}

fn box_from(text: &str) -> Option<(i64, [f64; 3])> {
    let (feature, sides) = text.split_once(' ')?;
    let sides: Vec<f64> = sides.split(' ').map(str::parse).collect::<Result<_, _>>().ok()?;
    Some((feature.parse().ok()?, sides.try_into().ok()?))
}

/// `r` as the text a property holds.
pub(crate) fn rotation_text(r: &Rotation) -> String {
    r.iter().flatten().map(|v| format!("{}", (v * 1e9).round() / 1e9)).collect::<Vec<_>>().join(" ")
}

fn rotation_of(text: &str) -> Option<Rotation> {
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

    /// Whether it is the box the import made under the name `made_as`.
    fn is_box_named(&self, made_as: &str) -> bool {
        // SolidCraft numbers a name already taken: `-K1 (2)`.
        let is = self.name.strip_prefix(made_as).is_some_and(|rest| rest.is_empty() || (rest.starts_with(" (") && rest.ends_with(')')));
        self.direct && self.plain && is
    }
}

/// The design as one run reads it.
pub(crate) struct Design {
    /// Every placed component of the panel, in the design's order, with its bodies where they are now.
    pub(crate) built: Vec<Built>,
    /// Commands the reading took.
    pub(crate) commands: usize,
    /// Every component there is, placed or not, with how many bodies are made in it, and the one that is active.
    pub(crate) components: BTreeMap<i64, usize>,
    pub(crate) active: i64,
    /// Whether the outline's component is placed now, not suppressed.
    pub(crate) outline_live: bool,
    /// The names of the parts that belong to nothing ECAD knows and have a body: each the outermost component, or the body when it
    /// is in none.
    pub(crate) loose: Vec<String>,
}

impl Built {
    /// The box round everything it holds, or `None` with no body.
    pub(crate) fn block(&self) -> Option<Block> {
        Block::around(&self.name, self.bodies.iter().map(|b| &b.block))
    }

    /// Whether all it holds is the stand-in the import made for a device with no size: a box somebody gave another size is one of that size.
    pub(crate) fn is_stand_in(&self) -> bool {
        let [one] = self.bodies.as_slice() else { return false };
        let near = |a: f64, b: f64| (a - b).abs() <= 1e-6 * b;
        // At an angle the box round it is larger, and its volume is not.
        let is_cube =
            near(one.counted.volume, PLACEHOLDER_MM.powi(3)) && (!one.is_block() || one.block.size().iter().all(|s| near(*s, PLACEHOLDER_MM)));
        self.says.is_placeholder && self.set_aside.is_none() && one.direct && one.plain && is_cube
    }

    /// Leave out the import's box, named `made_as`, when the component holds a model as well.
    pub(crate) fn set_box_aside(&mut self, made_as: &str) {
        let found = self.bodies.iter().position(|b| b.is_box_named(made_as));
        if let Some(i) = found.filter(|_| self.bodies.len() > 1) {
            self.set_aside = Some(self.bodies.remove(i).name);
        }
    }

    /// The name of the import's box, made for the device then called `made_as`, whether a model stands in its place or not.
    pub(crate) fn box_name(&self, made_as: &str) -> Option<&str> {
        self.set_aside.as_deref().or_else(|| self.bodies.iter().find(|b| b.is_box_named(made_as)).map(Body::name))
    }

    /// Whether all it holds is one box made in it.
    pub(crate) fn is_one_box(&self) -> bool {
        matches!(self.bodies.as_slice(), [one] if one.direct && one.plain) && self.set_aside.is_none()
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

    /// Whether this component is placed inside `other`.
    pub(crate) fn is_inside(&self, other: &Built) -> bool {
        self.path.len() > other.path.len() && self.path.starts_with(&other.path)
    }
}

/// What a component of the design says it is.
struct Tagged {
    role: String,
    device: Option<String>,
    home: Option<Home>,
    manufacturer_part_no: Option<String>,
    says: Says,
}

/// The enclosure and location a component's properties name, when they name both.
fn home_of(props: &Value) -> Option<Home> {
    let text = |key: &str| props[key].as_str().map(str::to_string);
    let location = Location { id: text("ecad.location_id")?, designation: text("ecad.location")? };
    Some(Home { enclosure: text("ecad.enclosure")?, location })
}

/// One placement still to be walked: its component, the way to it and the panel component that holds it.
struct Step {
    component: i64,
    path: Vec<Value>,
    names: Vec<String>,
    owner: Option<usize>,
    rotation: Rotation,
}

/// One body as `inspect.measure` gives it.
pub(crate) struct Measured {
    block: Block,
    plain: bool,
    counted: Counted,
}

impl Measured {
    pub(crate) fn block(&self) -> &Block {
        &self.block
    }
}

/// Every body measured, by its name in the design.
pub(crate) type World = BTreeMap<String, Measured>;

/// Measure `bodies`, or with none given every body of the design, and how many commands that took.
///
/// # Errors
/// Whatever the command refuses.
pub(crate) fn measure(host: &mut dyn Host, bodies: Option<&[String]>) -> Result<(World, usize), Error> {
    let mut world = World::new();
    let mut commands = 0;
    loop {
        let mut args = json!({"limit": MEASURED_AT_ONCE, "offset": commands * MEASURED_AT_ONCE});
        if let Some(names) = bodies {
            args["bodies"] = json!(names);
        }
        let measured = host.run("inspect.measure", &args)?;
        commands += 1;
        for b in measured["bodies"].as_array().into_iter().flatten() {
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
            return Ok((world, commands));
        }
    }
}

fn box_of(name: &str, v: &Value) -> Option<Block> {
    let p = |v: &Value| -> Option<[f64; 3]> { Some([v.get(0)?.as_f64()?, v.get(1)?.as_f64()?, v.get(2)?.as_f64()?]) };
    Some(Block { name: name.to_string(), min: p(&v["min"])?, max: p(&v["max"])? })
}

/// The design's panel. `ours` is the outline's component, when one was made.
///
/// # Errors
/// `unsupported` for a design with more components than one run may ask about, or placed too often or too deep;
/// `cancelled`; whatever a command refuses.
pub(crate) fn read(host: &mut dyn Host, ours: Option<i64>) -> Result<Design, Error> {
    let list = host.run("component.list", &json!({"bodies": true}))?;
    let comps: Vec<(i64, &Value)> = list["components"].as_array().into_iter().flatten().filter_map(|c| Some((c["id"].as_i64()?, c))).collect();
    if comps.len() + 16 > MAX_COMMANDS {
        return Err(Error::Unsupported(format!(
            "this design has {} components and one run of the plugin may make {MAX_COMMANDS} commands",
            comps.len()
        )));
    }
    let mut commands = 1;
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
        commands += 1;
        let meta = host.run("component.metadata", &json!({"component": id}))?;
        let props = &meta["properties"];
        if let Some(role) = props["ecad.role"].as_str() {
            let text = |key: &str| props[key].as_str().map(str::to_string);
            let says = Says {
                run: text("ecad.run").zip(props["ecad.run_of"].as_str().and_then(|s| s.parse().ok())),
                run_type: text("ecad.run_type"),
                is_placeholder: props["ecad.placeholder"].is_string(),
                drawn: text("ecad.drawn"),
                turn: props["ecad.turn"].as_str().and_then(|s| s.parse().ok()).filter(|t: &u16| *t < 360 && t.is_multiple_of(90)).unwrap_or(0),
                base: props["ecad.base"].as_str().and_then(rotation_of),
                face: text("ecad.face"),
                made: props["ecad.box"].as_str().and_then(box_from),
            };
            tagged.insert(
                *id,
                Tagged {
                    role: role.to_string(),
                    device: props["ecad.device"].as_str().map(str::to_string),
                    home: home_of(props),
                    manufacturer_part_no: meta["part_number"].as_str().filter(|s| !s.trim().is_empty()).map(str::to_string),
                    says,
                },
            );
        }
    }

    let (world, measuring) = measure(host, None)?;
    commands += measuring;

    let by_id: BTreeMap<i64, &Value> = comps.iter().copied().collect();
    let mut built: Vec<Built> = Vec::new();
    let mut loose: Vec<(Vec<Value>, String)> = Vec::new();
    let mut first_placement: BTreeSet<&str> = BTreeSet::new();
    let mut steps = vec![Step { component: 0, path: Vec::new(), names: Vec::new(), owner: None, rotation: NOT_TURNED }];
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
                component: step.component,
                role: t.role.clone(),
                device: t.device.clone(),
                home: t.home.clone(),
                manufacturer_part_no: t.manufacturer_part_no.clone(),
                says: t.says.clone(),
                rotation: step.rotation,
                path: step.path.clone(),
                bodies: Vec::new(),
                set_aside: None,
            });
        }
        for name in component["bodies"].as_array().into_iter().flatten().filter_map(Value::as_str) {
            let further = format!("{name} ({})", step.names.join("/"));
            // One placement of each body goes by its plain name.
            let found = world.get(further.as_str()).or_else(|| if first_placement.insert(name) { world.get(name) } else { None });
            let Some(found) = found else { continue };
            if let Some(holder) = owner.and_then(|i| built.get_mut(i)) {
                holder.bodies.push(Body {
                    name: name.to_string(),
                    block: Block { name: name.to_string(), ..found.block.clone() },
                    direct: own.is_some(),
                    path: step.path.clone(),
                    plain: found.plain,
                    counted: found.counted.clone(),
                });
            } else {
                // Of a model that is no part of the panel, its outermost component is named, once.
                let top: Vec<Value> = step.path.iter().take(1).cloned().collect();
                let outermost = placed_in.get(&0).into_iter().flatten().find(|(o, _, _)| Some(&o["id"]) == top.first());
                let named = outermost.and_then(|(_, _, id)| by_id.get(id)).and_then(|c| c["name"].as_str()).unwrap_or(name);
                if top.is_empty() || !loose.iter().any(|(t, _)| *t == top) {
                    loose.push((top, named.to_string()));
                }
            }
        }
        // Last in, first out: pushed in reverse to walk them in the design's order.
        for (placed, name, inner) in placed_in.get(&step.component).into_iter().flatten().rev() {
            let mut path = step.path.clone();
            path.push(placed["id"].clone());
            let mut names = step.names.clone();
            names.push(name.clone());
            let rotation = facing::after(&step.rotation, &placement_of(placed));
            steps.push(Step { component: *inner, path, names, owner, rotation });
        }
    }
    let outline_live = comps.iter().any(|(id, c)| Some(*id) == ours && c["occurrences"].as_array().is_some_and(|o| !o.is_empty()));
    let components = comps.iter().map(|(id, c)| (*id, c["bodies"].as_array().map_or(0, Vec::len))).collect();
    Ok(Design {
        built,
        commands,
        components,
        active: list["active"].as_i64().unwrap_or(0),
        outline_live,
        loose: loose.into_iter().map(|(_, name)| name).collect(),
    })
}
