//! Which part in 3D each device of the panel is: the table of devices, and linking a device to a part by hand.
//!
//! # Semantics
//! - A device's part is the component that carries `ecad.role` = `device` and the device's id in `ecad.device`. Nothing else
//!   keeps a link, so an undo, a copy and a deleted part are right at the next reading, whoever did it.
//! - [`read`] takes one list of the components and asks each for its properties: SolidCraft has no one command for all of them
//!   that a run which only reads may use.
//! - A device is **linked** when exactly one part, placed once, is it. One on more parts, or on a part placed more than once,
//!   is said in words, and so is a part whose device the export does not hold.
//! - **assign** links a device to the component named or to what is selected in 3D: a face, an edge or a body stands for its
//!   component, or for the device's part it lies in, or for the linked design it came from. Every other part that was the
//!   device loses the link. Only properties change, never a shape, a name or a part number.
//! - **unassign** takes the link off every part that is the device.
//! - **detailed** and **outline** choose how `send` draws the parts picked: devices, and the plate and the door, which have a row at the
//!   table's end for that. The choice is on the component (`ecad.drawn`), so it stays with it.
//! - Several rows can be picked. Assign takes one, all else does every row.
//! - **goto** selects a device's part and fits the view to it. A click on a row keeps a part selected that could be assigned, as
//!   the row is then being picked for that; a double-click always goes.
//! - Every run here, and an import, fills the table anew. SolidCraft gives a run on opening the workspace or after a change of
//!   the design too small a budget to read a cabinet, so after an undo and in a design just opened the person presses Refresh,
//!   and the panel says so ([`opened`]).
//!
//! Excludes: which bodies make up a part and where it stands (`design`, `standing`).

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Value, json};

use crate::design::{placement_of, rotation_text};
use crate::entries::MAX_COMMANDS;
use crate::exchange;
use crate::facing::{self, NOT_TURNED, Rotation};
use crate::{Error, Host};

/// Most components one run looks at.
const MAX_COMPONENTS: usize = MAX_COMMANDS - 100;
/// Most components of an import listed in the same run, which made each with three commands or more.
const MAX_IMPORTED: u64 = 800;
/// Most placements of one component looked at, and how deep they may nest.
const MAX_PLACEMENTS: usize = 50;
const MAX_DEPTH: usize = 64;
/// Most names one sentence lists.
const MAX_NAMED: usize = 5;
/// Most characters on one line above the table, in a panel along the bottom of the window.
const LINE_CHARS: usize = 110;
/// What a row's id starts with when it is a part's and not a device's.
const PART_ROW: &str = "component:";
/// The properties that make a component a device's part.
const LINK_PROPERTIES: [&str; 11] = [
    "ecad.role",
    "ecad.enclosure",
    "ecad.device",
    "ecad.location",
    "ecad.location_id",
    "ecad.face",
    "ecad.placeholder",
    "ecad.turn",
    "ecad.base",
    "ecad.box",
    DRAWN,
];
/// How the part is drawn for ECAD.
const DRAWN: &str = "ecad.drawn";

/// One row of the table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    /// The device's ECAD id, or `component:<id>` for a part whose device the export does not hold.
    pub id: String,
    pub tag: String,
    pub description: String,
    pub part_number: String,
    pub location: String,
    /// The part in 3D, or in words that there is none or more than one.
    pub part: String,
    /// How it is drawn for ECAD.
    pub drawn: String,
}

/// One component of the design.
#[derive(Debug, Clone, Default)]
struct Part {
    id: i64,
    name: String,
    parent: i64,
    link: Option<i64>,
    /// Whether it or anything placed in it has a body.
    has_body: bool,
    /// Its placements: each the occurrence and the component that one is in.
    occurrences: Vec<(i64, i64)>,
    role: Option<String>,
    device: Option<String>,
    enclosure: Option<String>,
    location: Option<String>,
    drawn: Option<String>,
}

/// One device of the export.
#[derive(Debug, Clone)]
struct Wanted {
    id: String,
    tag: Option<String>,
    description: String,
    part_number: String,
    location: (String, String),
    /// How ECAD has it turned on its face, in degrees.
    turn: Option<u64>,
}

impl Wanted {
    fn name(&self) -> &str {
        self.tag.as_deref().unwrap_or(&self.id)
    }
}

/// The panel's devices and the design's components as they are now.
#[derive(Debug, Clone)]
pub struct Links {
    enclosure: String,
    devices: Vec<Wanted>,
    parts: BTreeMap<i64, Part>,
    /// How each occurrence stands turned in the component it is in; one that is not turned is not here.
    turns: BTreeMap<i64, Rotation>,
}

/// What [`read`] found.
#[derive(Debug, Clone)]
pub enum Found {
    Links(Links),
    /// The design holds no panel to list, in words.
    NoPanel(&'static str),
}

/// A text that is there and not empty.
fn text(v: &Value) -> Option<String> {
    v.as_str().filter(|s| !s.is_empty()).map(str::to_string)
}

fn list(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or_default()
}

/// The devices of the panel this design holds and the parts they are now.
///
/// # Errors
/// `unsupported` for a design with more components than a run may look at; whatever a command refuses.
pub fn read(host: &mut dyn Host) -> Result<Found, Error> {
    let stored = host.run("storage.get", &json!({}))?;
    let panel = &stored["document"]["panel"];
    if panel.is_null() {
        return Ok(Found::NoPanel("No panel is imported in this design"));
    }
    if panel["version"] != exchange::VERSION {
        return Ok(Found::NoPanel("This panel was imported from a file of an older ECADCraft: export it again and import it into a new design"));
    }
    let listed = host.run("component.list", &json!({"compact": true}))?;
    let mut parts: BTreeMap<i64, Part> = BTreeMap::new();
    let mut turns = BTreeMap::new();
    for c in list(&listed["components"]) {
        let occurrences: Vec<(i64, i64)> =
            list(&c["occurrences"]).iter().filter_map(|o| Some((o["id"].as_i64()?, o["parent"].as_i64().unwrap_or(0)))).collect();
        turns.extend(list(&c["occurrences"]).iter().filter_map(|o| Some((o["id"].as_i64()?, placement_of(o)))).filter(|(_, r)| *r != NOT_TURNED));
        let Some(id) = c["id"].as_i64() else { continue };
        // A component with no placement is not in the design now: it is suppressed.
        if id != 0 && occurrences.is_empty() {
            continue;
        }
        let part = Part {
            id,
            name: text(&c["name"]).unwrap_or_default(),
            parent: c["parent"].as_i64().unwrap_or(0),
            link: c["link"].as_i64(),
            has_body: c["bodies"].as_u64().is_some_and(|n| n > 0),
            occurrences,
            ..Part::default()
        };
        parts.insert(id, part);
    }
    if parts.len() > MAX_COMPONENTS {
        return Err(Error::Unsupported(format!(
            "this design has {} components and one run may look at {MAX_COMPONENTS}: simplify the models in it",
            parts.len()
        )));
    }
    for (id, p) in parts.iter_mut().filter(|(id, _)| **id != 0) {
        let meta = host.run("component.metadata", &json!({"component": id}))?;
        let of = |key: &str| text(&meta["properties"][key]);
        (p.role, p.device, p.enclosure, p.location) = (of("ecad.role"), of("ecad.device"), of("ecad.enclosure"), of("ecad.location"));
        p.drawn = of(DRAWN);
    }
    // A body counts for every component it is placed in.
    let with_body: Vec<i64> = parts.values().filter(|p| p.has_body).map(|p| p.id).collect();
    for id in with_body {
        let mut above: Vec<i64> = parts.get(&id).into_iter().flat_map(|p| p.occurrences.iter().map(|(_, parent)| *parent)).collect();
        while let Some(p) = above.pop().and_then(|id| parts.get_mut(&id)) {
            if !p.has_body {
                p.has_body = true;
                above.extend(p.occurrences.iter().map(|(_, parent)| *parent));
            }
        }
    }
    let devices = (list(&panel["devices"]).iter())
        .filter_map(|d| {
            Some(Wanted {
                id: text(&d["id"])?,
                tag: text(&d["tag"]),
                description: text(&d["description"]).unwrap_or_default(),
                part_number: text(&d["exported"]["manufacturer_part_no"]).unwrap_or_default(),
                location: (text(&d["location"]["designation"]).unwrap_or_default(), text(&d["location"]["id"]).unwrap_or_default()),
                turn: d["turn"].as_u64(),
            })
        })
        .collect();
    Ok(Found::Links(Links { enclosure: text(&panel["enclosure"]).unwrap_or_default(), devices, parts, turns }))
}

/// `names`, at most [`MAX_NAMED`] of them.
fn named<'a>(names: impl Iterator<Item = &'a str>) -> String {
    let names: Vec<&str> = names.collect();
    let shown = names.iter().take(MAX_NAMED).copied().collect::<Vec<_>>().join(", ");
    if names.len() > MAX_NAMED { format!("{shown} and {} more", names.len() - MAX_NAMED) } else { shown }
}

/// The names of `parts` as a message gives a component's, in backquotes: an imported one is named as its device is.
fn quoted(parts: &[&Part]) -> String {
    let names: Vec<String> = parts.iter().map(|p| format!("`{}`", p.name)).collect();
    named(names.iter().map(String::as_str))
}

/// `-K2` before `-K10`: digits compare as numbers.
fn in_order(a: &str, b: &str) -> std::cmp::Ordering {
    let key = |s: &str| {
        let mut out: Vec<(u8, u64, char)> = Vec::new();
        let mut in_number = false;
        for c in s.chars() {
            match (c.to_digit(10), out.last_mut().filter(|_| in_number)) {
                (Some(d), Some(last)) => last.1 = last.1.saturating_mul(10).saturating_add(u64::from(d)),
                (Some(d), None) => out.push((0, u64::from(d), '0')),
                (None, _) => out.push((1, 0, c)),
            }
            in_number = c.is_ascii_digit();
        }
        out
    };
    key(a).cmp(&key(b)).then_with(|| a.cmp(b))
}

impl Links {
    /// The parts that are device `id`.
    fn parts_of(&self, id: &str) -> Vec<&Part> {
        self.parts.values().filter(|p| p.is_device() && p.device.as_deref() == Some(id)).collect()
    }

    /// The parts that carry a device the export does not hold.
    fn strays(&self) -> Vec<&Part> {
        let known: BTreeSet<&str> = self.devices.iter().map(|d| d.id.as_str()).collect();
        self.parts.values().filter(|p| p.is_device() && p.device.as_deref().is_some_and(|d| !known.contains(d))).collect()
    }

    /// Every placement of `part`, as the occurrences from the design down to it.
    fn placements(&self, part: &Part) -> Vec<Vec<i64>> {
        let mut found = Vec::new();
        let mut todo: Vec<(Vec<i64>, i64)> = part.occurrences.iter().rev().map(|(o, parent)| (vec![*o], *parent)).collect();
        while let Some((path, parent)) = todo.pop() {
            if found.len() >= MAX_PLACEMENTS || path.len() > MAX_DEPTH {
                break;
            }
            if parent == 0 {
                found.push(path.into_iter().rev().collect());
            } else if let Some(p) = self.parts.get(&parent) {
                todo.extend(p.occurrences.iter().rev().map(|(o, above)| ([path.as_slice(), &[*o]].concat(), *above)));
            }
        }
        found
    }

    /// How `part` stands turned in the design, at its first placement.
    fn rotation(&self, part: &Part) -> Rotation {
        let path = self.placements(part).into_iter().next().unwrap_or_default();
        path.iter().filter_map(|o| self.turns.get(o)).fold(NOT_TURNED, |all, r| facing::after(&all, r))
    }

    /// The plate and the door, which `send` draws as well.
    fn faces(&self) -> impl Iterator<Item = &Part> {
        ["plate", "door"].into_iter().flat_map(|role| self.parts.values().filter(move |p| p.role.as_deref() == Some(role) && p.has_body))
    }

    /// The device a person or an agent means by `word`: its id or its tag.
    fn device(&self, word: &str) -> Result<&Wanted, Error> {
        if let Some(d) = self.devices.iter().find(|d| d.id == word) {
            return Ok(d);
        }
        let tagged: Vec<&Wanted> = self.devices.iter().filter(|d| d.tag.as_deref() == Some(word)).collect();
        match tagged.as_slice() {
            [d] => Ok(d),
            [] => {
                Err(Error::invalid("device", format!("`{word}` is no device of this panel: press Refresh, or export the panel again in ECADCraft")))
            }
            more => Err(Error::invalid("device", format!("{} devices of this panel are tagged `{word}`: give the device's id", more.len()))),
        }
    }

    /// What the table says of a device's part, and whether it is linked.
    fn said_of(&self, parts: &[&Part]) -> (String, bool) {
        match parts {
            [] => ("not linked".into(), false),
            [p] => match self.placements(p).len() {
                n if n > 1 => (format!("{}, placed {n} times", p.name), false),
                _ if !p.has_body => (format!("{} (no body)", p.name), true),
                _ => (p.name.clone(), true),
            },
            more => (format!("on {} parts: {}", more.len(), named(more.iter().map(|p| p.name.as_str()))), false),
        }
    }

    /// The table: the devices with no part first, then the rest, each by tag, then the parts whose device the export does not hold, and
    /// last the plate and the door.
    pub fn rows(&self) -> Vec<Row> {
        let mut rows: Vec<(bool, Row)> = (self.devices.iter())
            .map(|d| {
                let parts = self.parts_of(&d.id);
                let row = Row {
                    id: d.id.clone(),
                    tag: d.name().to_string(),
                    description: d.description.clone(),
                    part_number: d.part_number.clone(),
                    location: d.location.0.clone(),
                    part: self.said_of(&parts).0,
                    drawn: if let [p] = parts.as_slice() { p.drawn_as() } else { "" }.into(),
                };
                (!parts.is_empty(), row)
            })
            .collect();
        rows.sort_by(|(a, x), (b, y)| a.cmp(b).then_with(|| in_order(&x.tag, &y.tag)));
        let strays = self.strays().into_iter().map(|p| Row {
            id: format!("{PART_ROW}{}", p.id),
            tag: if p.enclosure.as_deref().is_some_and(|e| e != self.enclosure) { "(of another cabinet)" } else { "(not in the export)" }.into(),
            description: String::new(),
            part_number: String::new(),
            location: p.location.clone().unwrap_or_default(),
            part: p.name.clone(),
            drawn: String::new(),
        });
        let faces = self.faces().map(|p| Row {
            id: format!("{PART_ROW}{}", p.id),
            tag: if p.role.as_deref() == Some("door") { "(door)" } else { "(mounting plate)" }.into(),
            description: String::new(),
            part_number: String::new(),
            location: String::new(),
            part: p.name.clone(),
            drawn: p.drawn_as().into(),
        });
        rows.into_iter().map(|(_, r)| r).chain(strays).chain(faces).collect()
    }

    /// How many devices are linked, and what is wrong, if anything.
    pub fn state(&self) -> [String; 2] {
        let mut linked = 0usize;
        let mut wrong: Vec<String> = Vec::new();
        let mut twice: Vec<&str> = Vec::new();
        for d in &self.devices {
            let parts = self.parts_of(&d.id);
            if self.said_of(&parts).1 {
                linked += 1;
            } else if !parts.is_empty() {
                twice.push(d.name());
            }
        }
        if !twice.is_empty() {
            let verb = if twice.len() == 1 { "is" } else { "are" };
            wrong.push(format!("{} {verb} in 3D more than once: select the right part, pick the device and press Assign.", named(twice.into_iter())));
        }
        let strays = self.strays();
        if !strays.is_empty() {
            let (noun, verb) = if strays.len() == 1 { ("part", "carries a device") } else { ("parts", "carry devices") };
            wrong.push(format!("{} {noun} {verb} this export does not hold: assign or unassign {}.", strays.len(), quoted(&strays)));
        }
        [format!("{linked} of {} linked", self.devices.len()), wrong.join(" ")]
    }
}

impl Part {
    fn is_device(&self) -> bool {
        self.role.as_deref() == Some("device")
    }

    fn is_face(&self) -> bool {
        matches!(self.role.as_deref(), Some("plate" | "door"))
    }

    /// How `send` draws it, as the table shows it.
    fn drawn_as(&self) -> &'static str {
        match self.drawn.as_deref() {
            Some("detailed") => "Detailed",
            Some("outline") => "Outline",
            _ if self.is_face() => "Outline",
            _ => "Detailed",
        }
    }
}

fn fill(host: &mut dyn Host, l: &Links, message: &str) {
    let lines: Vec<String> = l.state().iter().map(String::as_str).chain([message]).flat_map(|s| crate::panel_lines(s, LINE_CHARS)).collect();
    host.show_devices(&lines, Some(&l.rows()));
}

/// Fill the panel of devices from the design as it is now, with `message` under the count.
///
/// # Errors
/// As [`read`].
pub fn show(host: &mut dyn Host, message: &str) -> Result<Found, Error> {
    let found = read(host)?;
    match &found {
        Found::Links(l) => fill(host, l, message),
        Found::NoPanel(why) => host.show_devices(&[format!("{why}.")], Some(&[])),
    }
    Ok(found)
}

/// An import made `components`: list its devices when that fits in the commands the import's run has left. The import is done
/// whether or not they can be listed now, so a refusal only leaves it to Refresh.
pub fn imported(host: &mut dyn Host, components: Option<u64>) {
    if components.is_none_or(|n| n > MAX_IMPORTED) || show(host, "").is_err() {
        opened(host);
    }
}

/// The workspace was opened: say how to fill the table, and leave the rows of an earlier reading of this design.
pub fn opened(host: &mut dyn Host) {
    host.show_devices(&["Press Refresh to list the devices as they are now.".into()], None);
}

/// `devices`: list the panel's devices with the part each is, in the table and in the reply.
///
/// # Errors
/// As [`read`]; `unsupported` for a design with no panel.
pub fn devices(host: &mut dyn Host) -> Result<Value, Error> {
    match show(host, "")? {
        Found::Links(l) => {
            let rows: Vec<Value> = (l.devices.iter())
                .map(|d| {
                    let parts: Vec<Value> = l.parts_of(&d.id).iter().map(|p| json!({"component": p.id, "name": p.name, "placements": l.placements(p).len()})).collect();
                    json!({"id": d.id, "tag": d.tag, "description": d.description, "part_number": d.part_number, "location": d.location.0, "linked": l.said_of(&l.parts_of(&d.id)).1, "drawn": l.parts_of(&d.id).first().map(|p| p.drawn_as()), "parts": parts})
                })
                .collect();
            let strays: Vec<Value> = l.strays().iter().map(|p| json!({"component": p.id, "name": p.name, "device": p.device})).collect();
            let [linked, wrong] = l.state();
            Ok(json!({"devices": rows, "not_in_export": strays, "said": format!("{linked}. {wrong}").trim_end()}))
        }
        Found::NoPanel(why) => Ok(json!({"devices": [], "not_in_export": [], "said": format!("{why}.")})),
    }
}

fn links(host: &mut dyn Host) -> Result<Links, Error> {
    match read(host)? {
        Found::Links(l) => Ok(l),
        Found::NoPanel(why) => Err(Error::Unsupported(why.into())),
    }
}

/// What a row or an agent names: a device of the export, or a part by its row, which may be the plate or the door.
enum Subject<'a> {
    Device(&'a Wanted),
    Part(&'a Part),
}

/// All that is picked: SolidCraft gives the rows as one text with commas between them.
fn subjects<'a>(l: &'a Links, params: &Value) -> Result<Vec<Subject<'a>>, Error> {
    let word = |key: &str| params[key].as_str().map(str::trim).filter(|s| !s.is_empty());
    if let Some(device) = word("device") {
        // A tag may hold a comma.
        return named_by(l, device).map(|s| vec![s]);
    }
    let rows = word("row").ok_or_else(|| Error::invalid("device", "no device is picked: click one in the list first"))?;
    rows.split(',').map(|r| named_by(l, r.trim())).collect()
}

fn named_by<'a>(l: &'a Links, named: &str) -> Result<Subject<'a>, Error> {
    match named.strip_prefix(PART_ROW) {
        Some(id) => {
            let part = id.parse().ok().and_then(|id: i64| l.parts.get(&id)).filter(|p| p.is_device() || p.is_face());
            part.map(Subject::Part)
                .ok_or_else(|| Error::invalid("row", "that part is no longer in the design or carries no device now: press Refresh"))
        }
        None => l.device(named).map(Subject::Device),
    }
}

/// What is selected in 3D, as the one component it stands for.
enum Selected<'a> {
    Nothing,
    /// It stands for no one component, in words.
    Unfit(String),
    /// The component, and the one at the top of what it lies in when only a piece of that was selected.
    One(&'a Part, Option<&'a Part>),
}

/// The component a picked body of `part` stands for.
fn holder<'a>(l: &'a Links, part: &'a Part) -> (&'a Part, Option<&'a Part>) {
    let up = |p: &Part| l.parts.get(&p.parent).filter(|a| a.id != 0);
    let mut above = Some(part);
    let mut top = part;
    for _ in 0..MAX_DEPTH {
        let Some(p) = above else { break };
        if p.is_device() {
            return (p, None);
        }
        if p.role.is_some() {
            break;
        }
        top = p;
        above = up(p);
    }
    (part, Some(top).filter(|t| t.id != part.id))
}

fn selected<'a>(host: &mut dyn Host, l: &'a Links) -> Result<Selected<'a>, Error> {
    let reply = host.run("selection.get", &json!({}))?;
    let mut found: Vec<(&Part, Option<&Part>)> = Vec::new();
    for item in list(&reply["items"]) {
        let Some(part) = item["component"]["id"].as_i64().and_then(|id| l.parts.get(&id)) else {
            return Ok(Selected::Unfit("what is selected is not a part: select a component, or a body or face of one".into()));
        };
        if part.id == 0 {
            return Ok(Selected::Unfit(
                "the body selected is in no component: right-click it, make a component of it (Create Components from Bodies), and select that"
                    .into(),
            ));
        }
        // A piece of a linked design cannot carry anything of its own.
        let whole = part.link.and_then(|id| l.parts.get(&id));
        let one = match whole {
            Some(whole) => (whole, None),
            None if item["kind"] == "occurrence" => (part, None),
            None => holder(l, part),
        };
        if !found.iter().any(|(p, _)| p.id == one.0.id) {
            found.push(one);
        }
    }
    Ok(match found.as_slice() {
        [] => Selected::Nothing,
        [(p, top)] => Selected::One(p, *top),
        more => {
            Selected::Unfit(format!("{} parts are selected ({}): select one", more.len(), quoted(&more.iter().map(|(p, _)| *p).collect::<Vec<_>>())))
        }
    })
}

/// The component an agent names: its id or its name.
fn component<'a>(l: &'a Links, v: &Value) -> Result<&'a Part, Error> {
    let id = v.as_i64().or_else(|| v.as_str().and_then(|s| s.trim().parse().ok()));
    let by_id = id.and_then(|id| l.parts.get(&id));
    let by_name = || -> Vec<&Part> { v.as_str().map(|n| l.parts.values().filter(|p| p.name == n.trim()).collect()).unwrap_or_default() };
    let part = match by_name().as_slice() {
        [p] => Some(*p),
        [] => by_id,
        more => return Err(Error::invalid("component", format!("{} components are named {v}: give its id", more.len()))),
    };
    part.filter(|p| p.id != 0).ok_or_else(|| Error::invalid("component", format!("this design has no component {v}")))
}

/// What a component with a role that is no device's is, for a message.
fn role_said(role: &str) -> &'static str {
    match role {
        "enclosure" => "the enclosure",
        "plate" => "the mounting plate",
        "door" => "the door",
        "plate runs" | "door runs" => "the rails and trunking",
        "plate run" | "door run" => "a rail or a trunking run",
        _ => "the outline ECAD Panel draws from",
    }
}

fn unlink(host: &mut dyn Host, part: &Part) -> Result<(), Error> {
    let none: serde_json::Map<String, Value> = LINK_PROPERTIES.iter().map(|k| ((*k).to_string(), Value::Null)).collect();
    host.run("component.metadata.set", &json!({"component": part.id, "properties": none})).map(|_| ())
}

/// `assign`: make the component named, or the one selected in 3D, the part of a device.
///
/// # Errors
/// `invalid-input` when no device, or not exactly one component, is named or selected; `unsupported` for a component that is the
/// cabinet's own or is placed more than once; whatever a command refuses.
pub fn assign(host: &mut dyn Host, params: &Value) -> Result<Value, Error> {
    let l = links(host)?;
    let device = match subjects(&l, params)?.as_slice() {
        [Subject::Device(d)] => *d,
        [Subject::Part(p)] if p.is_face() => return Err(Error::invalid("row", "this row is no device: pick the device the part should be")),
        [Subject::Part(_)] => {
            return Err(Error::invalid("row", "this row is a part whose device this export does not hold: pick the device it should be"));
        }
        several => return Err(Error::invalid("row", format!("{} rows are picked and a part is one device: pick one", several.len()))),
    };
    let (part, top) = if params["component"].is_null() {
        match selected(host, &l)? {
            Selected::One(p, top) => (p, top),
            Selected::Nothing => {
                return Err(Error::invalid(
                    "component",
                    format!("nothing is selected in 3D: select the part that is {}, then press Assign", device.name()),
                ));
            }
            Selected::Unfit(why) => return Err(Error::invalid("component", why)),
        }
    } else {
        (component(&l, &params["component"])?, None)
    };
    if let Some(role) = part.role.as_deref().filter(|_| !part.is_device()) {
        return Err(Error::Unsupported(format!("`{}` is {}, not a device: select the part that is {}", part.name, role_said(role), device.name())));
    }
    let places = l.placements(part).len();
    if places > 1 {
        return Err(Error::Unsupported(format!(
            "`{}` is in the design {places} times, and a device is one part: delete the others, or make this one independent (Paste New), and assign again",
            part.name
        )));
    }
    let others: Vec<&Part> = l.parts_of(&device.id).into_iter().filter(|p| p.id != part.id).collect();
    let was = part.device.as_deref();
    if others.is_empty() && was == Some(&device.id) {
        let how = "to change it, pick the device first, then select the other part in 3D and press Assign";
        return Ok(
            json!({"device": device.id, "component": part.id, "changed": false, "message": format!("{} is `{}` already; {how}.", device.name(), part.name)}),
        );
    }
    for p in &others {
        unlink(host, p)?;
    }
    // The way it is drawn goes with the device, and its turn is counted from how it stands now, which is how ECAD has it now.
    let drawn = others.first().and_then(|p| p.drawn.as_deref()).or(part.drawn.as_deref());
    host.run(
        "component.metadata.set",
        &json!({"component": part.id, "properties": {
            "ecad.role": "device", "ecad.enclosure": l.enclosure, "ecad.device": device.id, "ecad.location": device.location.0,
            "ecad.location_id": device.location.1, "ecad.face": null, "ecad.placeholder": null, "ecad.box": null,
            "ecad.turn": device.turn.map(|t| t.to_string()),
            "ecad.base": rotation_text(&l.rotation(part)), DRAWN: drawn
        }}),
    )?;
    let mut words = format!("Linked {} to `{}`.", device.name(), part.name);
    if let Some(top) = top {
        words.push_str(&format!(" It lies inside `{}`: to link all of that, select it in the browser and assign again.", top.name));
    }
    if !part.has_body {
        words.push_str(" It has no body yet, so it is not drawn.");
    }
    if !others.is_empty() {
        let (noun, verb) = if others.len() == 1 { ("keeps its shape and name", "is") } else { ("keep their shapes and names", "are") };
        words.push_str(&format!(" {} {noun} and {verb} no device now.", quoted(&others)));
    }
    if let Some(before) = was.filter(|w| *w != device.id) {
        words.push_str(&match l.devices.iter().find(|d| d.id == before) {
            Some(d) if l.parts_of(before).len() == 1 => format!(" It was {}, which has no 3D part now.", d.name()),
            Some(d) => format!(" It was {} before.", d.name()),
            None => " It carried a device this export does not hold.".into(),
        });
    }
    Ok(json!({"device": device.id, "component": part.id, "changed": true, "message": words}))
}

/// `unassign`: take the link off the parts that are a device, or off the part of a row whose device the export does not hold.
///
/// # Errors
/// `invalid-input` when no device is named; whatever a command refuses.
pub fn unassign(host: &mut dyn Host, params: &Value) -> Result<Value, Error> {
    let l = links(host)?;
    let (mut components, mut words) = (Vec::new(), Vec::new());
    for s in subjects(&l, params)? {
        let (parts, name) = match s {
            Subject::Device(d) => (l.parts_of(&d.id), Some(d.name())),
            Subject::Part(p) if p.is_face() => {
                return Err(Error::invalid("row", format!("`{}` is no device, so there is nothing to unassign", p.name)));
            }
            Subject::Part(p) => (vec![p], None),
        };
        for p in &parts {
            unlink(host, p)?;
        }
        words.push(unassigned(&parts, name));
        components.extend(parts.iter().map(|p| p.id));
    }
    Ok(json!({"components": components, "changed": !components.is_empty(), "message": words.join(" ")}))
}

fn unassigned(parts: &[&Part], name: Option<&str>) -> String {
    let names = quoted(parts);
    let keeps = if parts.len() == 1 { "keeps its shape" } else { "keep their shapes" };
    match name {
        Some(name) if parts.is_empty() => format!("{name} has no 3D part, so there is nothing to unassign."),
        Some(name) => format!("Unassigned {name}: {names} {keeps}, and {name} has no 3D part now."),
        None => format!("Unassigned {names}, which {keeps}."),
    }
}

/// `detailed` and `outline`: how `send` draws the devices picked, or the plate or the door.
///
/// # Errors
/// `invalid-input` when none is named, or none has a part; whatever a command refuses.
pub fn draw_as(host: &mut dyn Host, params: &Value, how: &str) -> Result<Value, Error> {
    let l = links(host)?;
    let (mut done, mut without, mut components) = (Vec::new(), Vec::new(), Vec::new());
    for s in subjects(&l, params)? {
        let (parts, name) = match s {
            Subject::Device(d) => (l.parts_of(&d.id), d.name()),
            Subject::Part(p) => (vec![p], p.name.as_str()),
        };
        if parts.is_empty() {
            without.push(name)
        } else {
            done.push(name)
        }
        components.extend(parts.iter().map(|p| p.id));
    }
    if components.is_empty() {
        return Err(Error::invalid("device", format!("{} has no 3D part, so there is nothing to draw", named(without.into_iter()))));
    }
    for c in &components {
        host.run("component.metadata.set", &json!({"component": c, "properties": {DRAWN: how}}))?;
    }
    let mut words = format!("Send to ECADCraft draws {} {}.", named(done.into_iter()), if how == "outline" { "as an outline" } else { "in detail" });
    if !without.is_empty() {
        words.push_str(&format!(" No 3D part: {}.", named(without.into_iter())));
    }
    Ok(json!({"components": components, "drawn": how, "message": words}))
}

/// `goto`: select a device's part and fit the view to it.
///
/// # Errors
/// `invalid-input` when no device is named; whatever a command refuses.
pub fn goto(host: &mut dyn Host, params: &Value) -> Result<Value, Error> {
    let l = links(host)?;
    let picked = subjects(&l, params)?;
    let mut parts = Vec::new();
    let mut names = Vec::new();
    for s in &picked {
        match s {
            Subject::Device(d) => {
                parts.extend(l.parts_of(&d.id));
                names.push(d.name());
            }
            Subject::Part(p) => {
                parts.push(*p);
                names.push(p.name.as_str());
            }
        }
    }
    let name = named(names.into_iter());
    if parts.is_empty() && picked.len() > 1 {
        let words = format!("None of these has a 3D part: {name}.");
        fill(host, &l, &words);
        return Ok(json!({"selected": [], "message": words}));
    }
    if parts.is_empty() {
        let words = format!("{name} has no 3D part. To give it one, select the part in 3D, click {name} and press Assign.");
        fill(host, &l, &words);
        return Ok(json!({"selected": [], "message": words}));
    }
    if params["event"] == "select"
        && picked.len() == 1
        && let Selected::One(p, _) = selected(host, &l)?
        && p.role.is_none()
    {
        let words = format!("`{}` stays selected: press Assign to make it {name}, or double-click {name} to go to its part.", p.name);
        fill(host, &l, &words);
        return Ok(json!({"selected": [], "message": words}));
    }
    let items: Vec<Value> = parts.iter().flat_map(|p| l.placements(p)).map(|path| json!({"type": "occurrence", "path": path})).collect();
    // After a drawing was sent its sheet is open, over the design.
    host.run("drawing.close", &json!({}))?;
    host.run("select.set", &json!({"items": items}))?;
    host.run("view.fit", &json!({}))?;
    fill(host, &l, "");
    Ok(json!({"selected": parts.iter().map(|p| p.id).collect::<Vec<_>>()}))
}
