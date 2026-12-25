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
//! - The outline's component and the two in it (`outline`) carry a role of their own, so nothing in them is ever read as
//!   the panel's, wherever the component is and whether it is suppressed or not.
//!
//! Excludes: which face a device is on (`standing`).

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Value, json};

use crate::drawing_map::Home;
use crate::entries::MAX_COMMANDS;
use crate::exchange::Location;
use crate::layout::Block;
use crate::{Error, Host};

/// Most placements of components read from one design, and how deep they may nest.
const MAX_PLACEMENTS: usize = 100_000;
const MAX_DEPTH: usize = 64;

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
}

/// One placed component of the panel.
#[derive(Debug, Clone)]
pub(crate) struct Built {
    pub(crate) name: String,
    pub(crate) role: String,
    /// The ECAD id it carries, for a device.
    pub(crate) device: Option<String>,
    /// The enclosure and location it carries, for a device.
    pub(crate) home: Option<Home>,
    pub(crate) manufacturer_part_no: Option<String>,
    /// Its placement: the ids of the occurrences from the design down to it.
    pub(crate) path: Vec<Value>,
    pub(crate) bodies: Vec<Body>,
    /// The import's box, when a model stands in its place: the body's name.
    pub(crate) set_aside: Option<String>,
}

impl Body {
    pub(crate) fn name(&self) -> &str {
        &self.name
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
}

impl Built {
    /// The box round everything it holds, or `None` with no body.
    pub(crate) fn block(&self) -> Option<Block> {
        Block::around(&self.name, self.bodies.iter().map(|b| &b.block))
    }

    /// Leave out the import's box, named `made_as`, when the component holds a model as well.
    pub(crate) fn set_box_aside(&mut self, made_as: &str) {
        // SolidCraft numbers a name already taken: `-K1 (2)`.
        let named = |n: &str| n.strip_prefix(made_as).is_some_and(|rest| rest.is_empty() || (rest.starts_with(" (") && rest.ends_with(')')));
        let found = self.bodies.iter().position(|b| b.direct && b.plain && named(&b.name));
        if let Some(i) = found.filter(|_| self.bodies.len() > 1) {
            self.set_aside = Some(self.bodies.remove(i).name);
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
    let mut commands = 2; // The list and the measuring.
    let mut tagged: BTreeMap<i64, Tagged> = BTreeMap::new();
    // What is placed in each component: the occurrence's id and name, and the component it places.
    let mut placed_in: BTreeMap<i64, Vec<(Value, String, i64)>> = BTreeMap::new();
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
            placed_in.entry(parent).or_default().push((o["id"].clone(), o["name"].as_str().unwrap_or_default().to_string(), *id));
        }
        commands += 1;
        let meta = host.run("component.metadata", &json!({"component": id}))?;
        let props = &meta["properties"];
        if let Some(role) = props["ecad.role"].as_str() {
            tagged.insert(
                *id,
                Tagged {
                    role: role.to_string(),
                    device: props["ecad.device"].as_str().map(str::to_string),
                    home: home_of(props),
                    manufacturer_part_no: meta["part_number"].as_str().filter(|s| !s.trim().is_empty()).map(str::to_string),
                },
            );
        }
    }

    let measured = host.run("inspect.measure", &json!({}))?;
    let mut world: BTreeMap<&str, (Block, bool)> = BTreeMap::new();
    for b in measured["bodies"].as_array().into_iter().flatten() {
        if let Some((name, block)) = b["name"].as_str().and_then(|n| Some((n, box_of(n, &b["bbox"])?))) {
            let plain = b["faces"].as_u64() == Some(6) && b["face_types"]["plane"].as_u64() == Some(6);
            world.insert(name, (block, plain));
        }
    }

    let by_id: BTreeMap<i64, &Value> = comps.iter().copied().collect();
    let mut built: Vec<Built> = Vec::new();
    let mut first_placement: BTreeSet<&str> = BTreeSet::new();
    let mut steps = vec![Step { component: 0, path: Vec::new(), names: Vec::new(), owner: None }];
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
                role: t.role.clone(),
                device: t.device.clone(),
                home: t.home.clone(),
                manufacturer_part_no: t.manufacturer_part_no.clone(),
                path: step.path.clone(),
                bodies: Vec::new(),
                set_aside: None,
            });
        }
        if let Some(holder) = owner.and_then(|i| built.get_mut(i)) {
            for name in component["bodies"].as_array().into_iter().flatten().filter_map(Value::as_str) {
                let further = format!("{name} ({})", step.names.join("/"));
                // One placement of each body goes by its plain name.
                let found = world.get(further.as_str()).or_else(|| if first_placement.insert(name) { world.get(name) } else { None });
                if let Some((block, plain)) = found {
                    holder.bodies.push(Body {
                        name: name.to_string(),
                        block: block.clone(),
                        direct: own.is_some(),
                        path: step.path.clone(),
                        plain: *plain,
                    });
                }
            }
        }
        // Last in, first out: pushed in reverse to walk them in the design's order.
        for (id, name, inner) in placed_in.get(&step.component).into_iter().flatten().rev() {
            let mut path = step.path.clone();
            path.push(id.clone());
            let mut names = step.names.clone();
            names.push(name.clone());
            steps.push(Step { component: *inner, path, names, owner });
        }
    }
    let outline_live = comps.iter().any(|(id, c)| Some(*id) == ours && c["occurrences"].as_array().is_some_and(|o| !o.is_empty()));
    let components = comps.iter().map(|(id, c)| (*id, c["bodies"].as_array().map_or(0, Vec::len))).collect();
    Ok(Design { built, commands, components, active: list["active"].as_i64().unwrap_or(0), outline_live })
}
