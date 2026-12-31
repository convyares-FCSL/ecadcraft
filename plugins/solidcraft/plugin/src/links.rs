//! Which part in 3D the enclosure, the door, the mounting plate and each device of the panel is: the list, and assigning by hand and by
//! name.
//!
//! # Semantics
//! - The lists (`list`) hold the enclosure, the door, the mounting plate and the fitted plates, and the devices of the record (`record`) in groups whose order
//!   does not change with what is assigned. Each is **assigned**
//!   when exactly one part, placed once, is it. What is on more parts, or on a part placed more than once, is said in words, and so is a
//!   part that belongs to another cabinet or to a device the export does not hold.
//! - How many are assigned is counted of the devices, and apart from them of the enclosure, the door, the plate and the fitted plates, of which those
//!   with none are named.
//! - **Rails** and **Trunking** are rows that any number of components can be, several in one press. What they hold is one rail or one piece
//!   of trunking per body (`rails`). Auto-assign leaves them alone.
//! - Each rail has a row too, to go to. Nothing is assigned to it.
//! - A part says itself what it is: `ecad.role`, the cabinet in `ecad.enclosure`, a device's id in `ecad.device`,
//!   a fitted plate's in `ecad.plate`. Nothing else keeps a
//!   link, so an undo, a copy and a deleted part are right at the next reading, whoever did it.
//! - [`read`] takes one list of the components and asks each for its properties: SolidCraft has no one command for all of them
//!   that a run which only reads may use. [`links_within`] is for one that edits and may make few commands.
//! - **assign** takes what is selected in 3D: a face, an edge or a body stands for its component, or for the
//!   device's part, the rails or the trunking it lies in, or for the linked design it came from. A body that lies loose in the design, or beside
//!   the parts of the panel in the component that holds them, stands for nothing: a component is to be made of it first. Every other part that was
//!   the same loses the link. Only properties change, never a shape, a name or a part number.
//! - **auto-assign** assigns whatever has no part yet to the one component that is called as it is in the list, `-F1` or `-F1:1`. Two
//!   that fit, or none, are left alone and named.
//! - **unassign** takes the link off. **detail-outline** swaps how `export` draws a device, the door or the plate, and **draw-as** sets it
//!   (`ecad.drawn`). A part whose lines were too many at the last `export` is an outline whatever is chosen, until `export` reads them from the
//!   folder; that is of the part, so another part in its place starts without it.
//! - SolidCraft gives a ribbon button no row. The click on a row is kept for it, outside the design (`pick`). A row has to be
//!   clicked again before a button gives it another part than the one it was dealt with, so that one click forgotten does not undo the last one.
//! - **assign-unassign** is the person's one button for both. It takes the row's part off when that part is selected or nothing is, and
//!   else assigns the part selected. Each further press takes the same part off or puts it back,
//!   also with nothing selected.
//!   A part of another device that is still selected from that device's own click or press is not taken from it.
//!
//! Excludes: showing a part (`go`), making one (`boxes`) and where they stand (`export`).

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Value, json};

use crate::design::{Built, Design, Place, Said, cabinet_turn, placement_of, rotation_of, rotation_text};
use crate::entries::MAX_COMMANDS;
use crate::facing::{self, NOT_TURNED, Rotation, Side};
use crate::list::{self, Drawn, Lists, Mark, PART_ROW, RAIL_ROW, Row, Spread};
use crate::location::{self, Location, Locations};
use crate::pick::{self, Located, Pick};
use crate::rails::{self, Rail};
use crate::record::{self, Held};
use crate::role::{Role, placed};
use crate::sheet::Sheets;
use crate::waiting;
use crate::{Error, Host, design, kept};

/// Most commands by which [`said_at_once`] asks what the components are, of the 256 an entry has that is no long job: it makes some thirty more.
const MOST_ASKED: usize = 200;
/// Most components one run looks at.
const MAX_COMPONENTS: usize = MAX_COMMANDS - 100;
/// Most placements of one component looked at, and how deep they may nest.
const MAX_PLACEMENTS: usize = 50;
const MAX_DEPTH: usize = 64;
/// Most names one sentence lists.
const MAX_NAMED: usize = 5;
/// Most names of each kind that assigning by name reports.
pub(crate) const MAX_REPORTED: usize = 30;
/// How the part is drawn for ECAD.
const DRAWN: &str = "ecad.drawn";
/// The properties that make a component what it is to the panel.
const LINK_PROPERTIES: [&str; 9] =
    ["ecad.role", "ecad.enclosure", "ecad.device", "ecad.plate", "ecad.turn", "ecad.base", DRAWN, location::AT, location::BY];

/// One component of the design.
#[derive(Debug, Clone)]
pub(crate) struct Part {
    pub(crate) id: i64,
    pub(crate) name: String,
    parent: i64,
    link: Option<i64>,
    /// Whether it or anything placed in it has a body.
    has_body: bool,
    /// Its placements: each the occurrence and the component that one is in.
    occurrences: Vec<(i64, i64)>,
    pub(crate) role: Option<Role>,
    /// The ECAD id it carries, for a device or a fitted plate.
    device: Option<String>,
    enclosure: Option<String>,
    drawn: Option<String>,
    /// How it stood when it was assigned, for a device or the mounting plate.
    base: Option<Rotation>,
    /// Where it is located, for rails and trunking.
    pub(crate) location: Location,
}

/// One thing of the panel that a part can be.
#[derive(Debug, Clone)]
pub(crate) struct Wanted {
    /// Its ECAD id, or its role's word.
    pub(crate) id: String,
    pub(crate) role: Role,
    /// What it is called: a device's tag, or the name of a part of the cabinet.
    tag: Option<String>,
    /// What the list calls it, when that is shorter.
    short: Option<String>,
    description: String,
    part_number: String,
    location: String,
    /// How ECAD has it turned on its face, in degrees.
    turn: Option<u64>,
}

impl Wanted {
    fn cabinet(role: Role) -> Wanted {
        let none = String::new;
        Wanted {
            id: role.word().into(),
            role,
            tag: Some(role.name().into()),
            short: None,
            description: none(),
            part_number: none(),
            location: none(),
            turn: None,
        }
    }

    /// The fitted plate `p` of the record.
    fn fitted_plate(p: &Value) -> Option<Wanted> {
        let part_number = text(&p["exported"]["manufacturer_part_no"]).unwrap_or_default();
        Some(Wanted { id: text(&p["id"])?, tag: text(&p["name"]), short: text(&p["short"]), part_number, ..Wanted::cabinet(Role::FittedPlate) })
    }

    pub(crate) fn name(&self) -> &str {
        self.tag.as_deref().unwrap_or(&self.id)
    }

    /// The group of its row, for a device.
    fn group(&self) -> Option<String> {
        (self.role == Role::Device).then(|| list::code(self.tag.as_deref().unwrap_or_default()))
    }

    /// What the list has no room for, as a sentence, or nothing.
    fn about(&self) -> String {
        let known: Vec<&str> = [self.description.as_str(), &self.part_number].into_iter().filter(|s| !s.is_empty()).collect();
        if known.is_empty() { String::new() } else { format!("{}: {}.", self.name(), known.join(", ")) }
    }
}

/// The panel's devices and the design's components as they are now.
#[derive(Debug, Clone)]
pub(crate) struct Links {
    pub(crate) enclosure: String,
    /// Where each device is located.
    pub(crate) locations: Locations,
    /// The cabinet's own parts, then the devices.
    wanted: Vec<Wanted>,
    parts: BTreeMap<i64, Part>,
    /// How each occurrence stands turned in the component it is in; one that is not turned is not here.
    turns: BTreeMap<i64, Rotation>,
    /// Whose lines were too many to read at the last `export`.
    too_many_lines: BTreeSet<String>,
    /// The rails, by their numbers.
    pub(crate) rails: Vec<Rail>,
    /// How many rails and how many pieces of trunking are assigned, wherever they stand.
    pieces: [usize; 2],
}

/// A text that is there and not empty.
fn text(v: &Value) -> Option<String> {
    v.as_str().filter(|s| !s.is_empty()).map(str::to_string)
}

fn list(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or_default()
}

/// The devices of `panel`, the record of this design in `document`, and the parts they are now.
///
/// # Errors
/// `unsupported` for a design with more components than a run may look at; whatever a command refuses.
fn read(host: &mut dyn Host, document: &Value, panel: &Value) -> Result<Links, Error> {
    Ok(read_all(host, document, panel, None)?.0)
}

/// What a read for an entry that is no long job asks for besides: which bodies of the design to measure, all with none.
type Within<'a> = Option<&'a dyn Fn(&Links, &[Built], &[Place]) -> Vec<String>>;

/// What the components in `parts` say, each asked for with one command.
fn said_by(host: &mut dyn Host, parts: &BTreeMap<i64, Part>) -> Result<Said, Error> {
    let mut said = Said::new();
    for id in parts.keys().filter(|id| **id != 0) {
        said.insert(*id, host.run("component.metadata", &json!({"component": id}))?);
    }
    Ok(said)
}

/// What the components in `parts` say, but for those inside a device: all that are placed in one component come with one command, SolidCraft's bill
/// of materials of it. One that has no row there, as it counts in no bill, is asked by itself.
///
/// # Errors
/// `unsupported` when that takes more than [`MOST_ASKED`] commands.
fn said_at_once(host: &mut dyn Host, parts: &BTreeMap<i64, Part>) -> Result<Said, Error> {
    let mut inside: BTreeMap<i64, BTreeSet<i64>> = BTreeMap::new();
    for p in parts.values() {
        for (_, parent) in &p.occurrences {
            inside.entry(*parent).or_default().insert(p.id);
        }
    }
    let mut said = Said::new();
    let (mut asked, mut seen, mut todo) = (0, BTreeSet::from([0]), vec![0]);
    let mut ask = |host: &mut dyn Host, command: &str, args: Value| {
        asked += 1;
        if asked > MOST_ASKED {
            return Err(Error::Unsupported(format!(
                "this design has more than {MOST_ASKED} assemblies beside its devices, too many for a form that shows a preview: simplify the models in it, \
                 or assign more of its devices"
            )));
        }
        host.run(command, &args)
    };
    while let Some(above) = todo.pop() {
        let Some(within) = inside.get(&above) else { continue };
        let bill = ask(host, "assembly.bom", json!({"component": above, "levels": "top", "group_by": ["definition"]}))?;
        for row in list(&bill["rows"]) {
            if let [id] = list(&row["components"])
                && let Some(id) = id.as_i64().filter(|id| within.contains(id))
            {
                said.insert(id, json!({"part_number": row["part_number"], "properties": row["properties"]}));
            }
        }
        for id in within {
            if !seen.insert(*id) {
                continue;
            }
            if !said.contains_key(id) {
                said.insert(*id, ask(host, "component.metadata", json!({"component": id}))?);
            }
            let role = said.get(id).and_then(|m| m["properties"]["ecad.role"].as_str());
            if Role::of(role) != Some(Role::Device) {
                todo.push(*id);
            }
        }
    }
    Ok(said)
}

/// As [`read`], and the design when it has rails or trunking. With `within` it is for an entry that is no long job.
fn read_all(host: &mut dyn Host, document: &Value, panel: &Value, within: Option<Within>) -> Result<(Links, Option<Design>), Error> {
    let listed = host.run("component.list", &json!({"compact": true}))?;
    let mut parts: BTreeMap<i64, Part> = BTreeMap::new();
    let mut turns = BTreeMap::new();
    for c in crate::listed(&listed, "component.list", "components")? {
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
            role: None,
            device: None,
            enclosure: None,
            drawn: None,
            base: None,
            location: Location::PLATE,
        };
        parts.insert(id, part);
    }
    if parts.len() > MAX_COMPONENTS {
        return Err(Error::Unsupported(format!(
            "this design has {} components and one run may look at {MAX_COMPONENTS}: simplify the models in it",
            parts.len()
        )));
    }
    let said = if within.is_some() { said_at_once(host, &parts)? } else { said_by(host, &parts)? };
    for (p, meta) in parts.iter_mut().filter_map(|(id, p)| Some((p, said.get(id)?))) {
        let of = |key: &str| text(&meta["properties"][key]);
        p.role = Role::of(of("ecad.role").as_deref());
        p.device = p.role.and_then(Role::id_property).and_then(of);
        (p.enclosure, p.drawn) = (of("ecad.enclosure"), of(DRAWN));
        p.base = of("ecad.base").as_deref().and_then(rotation_of);
        p.location = Location::of_properties(&meta["properties"]);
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
    let devices = record::devices(panel).filter_map(|d| {
        Some(Wanted {
            id: text(&d["id"])?,
            role: Role::Device,
            tag: text(&d["tag"]),
            short: None,
            description: text(&d["description"]).unwrap_or_default(),
            part_number: text(&d["exported"]["manufacturer_part_no"]).unwrap_or_default(),
            location: text(&d["location"]["designation"]).unwrap_or_default(),
            turn: d["exported"]["placement"]["turn"].as_u64(),
        })
    });
    let wanted =
        Role::CABINET.into_iter().map(Wanted::cabinet).chain(record::fitted_plates(panel).filter_map(Wanted::fitted_plate)).chain(devices).collect();
    let enclosure = text(&panel["enclosure"]).unwrap_or_default();
    let locations = Locations::of(document);
    let too_many_lines = kept::too_many_lines(document);
    let mut l = Links { enclosure, locations, wanted, parts, turns, too_many_lines, rails: Vec::new(), pieces: [0; 2] };
    // Nothing else of the list is measured.
    if !l.parts.values().any(|p| p.role.is_some_and(Role::is_runs)) {
        return Ok((l, None));
    }
    let design = match within.flatten() {
        Some(choose) => design::read_with(host, &l.enclosure, &l.locations, Some(&said), Some(&|built, places| choose(&l, built, places)))?,
        None => design::read_with(host, &l.enclosure, &l.locations, Some(&said), None)?,
    };
    let runs = rails::runs_in(&l.enclosure, &design.built);
    let of_rails = runs.iter().filter(|r| r.is_rail).count();
    l.pieces = [of_rails, runs.len() - of_rails];
    l.rails = rails::rails(runs, &Sheets::of(&design.built));
    Ok((l, Some(design)))
}

/// The panel this design holds, with its devices and the parts they are now.
///
/// # Errors
/// `unsupported` for a design with no panel, or an older record; as [`read`].
pub(crate) fn links(host: &mut dyn Host) -> Result<Links, Error> {
    let document = record::document(host)?;
    read(host, &document, &record::panel(&document)?)
}

/// As [`links`], and the design read for them when it has rails or trunking, for an entry that is no long job: with few commands however many devices there
/// are, and with only the bodies measured that `choose` names, when it is given. Its rails and their names are right when it names those of the
/// rails, and of the plate and the door where one has rails.
///
/// # Errors
/// As [`links`]; `unsupported` for a design with too many assemblies beside its devices.
pub(crate) fn links_within(host: &mut dyn Host, choose: Within) -> Result<(Links, Option<Design>), Error> {
    let document = record::document(host)?;
    read_all(host, &document, &record::panel(&document)?, Some(choose))
}

/// `names`, at most `most` of them.
pub(crate) fn some_of<'a>(names: impl Iterator<Item = &'a str>, most: usize) -> String {
    let names: Vec<&str> = names.collect();
    let shown = names.iter().take(most).copied().collect::<Vec<_>>().join(", ");
    if names.len() > most { format!("{shown} and {} more", names.len() - most) } else { shown }
}

fn named<'a>(names: impl Iterator<Item = &'a str>) -> String {
    some_of(names, MAX_NAMED)
}

/// The names of `parts` as a message gives a component's, in backquotes: a part may be called as a device is.
pub(crate) fn quoted(parts: &[&Part]) -> String {
    let names: Vec<String> = parts.iter().map(|p| format!("`{}`", p.name)).collect();
    named(names.iter().map(String::as_str))
}

/// `-K2` before `-K10`: digits compare as numbers.
pub(crate) fn in_order(a: &str, b: &str) -> std::cmp::Ordering {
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
    /// The parts that are `w`.
    pub(crate) fn parts_of(&self, w: &Wanted) -> Vec<&Part> {
        self.parts.values().filter(|p| self.is(p, w)).collect()
    }

    fn is(&self, p: &Part, w: &Wanted) -> bool {
        p.role == Some(w.role)
            && if w.role.id_property().is_some() { p.device.as_deref() == Some(&w.id) } else { p.enclosure.as_deref() == Some(&self.enclosure) }
    }

    /// What the device with the ECAD id `id` is called.
    pub(crate) fn name_of(&self, id: Option<&str>) -> Option<&str> {
        self.wanted.iter().find(|w| Some(w.id.as_str()) == id).map(Wanted::name)
    }

    /// The part number ECAD has for the device with the ECAD id `id`.
    pub(crate) fn part_number_of(&self, id: Option<&str>) -> Option<&str> {
        self.wanted.iter().find(|w| Some(w.id.as_str()) == id).map(|w| w.part_number.trim()).filter(|p| !p.is_empty())
    }

    /// Where the device or the fitted plate `w` is located, or `None` for the enclosure, the door and the mounting plate.
    pub(crate) fn location_of(&self, w: &Wanted) -> Option<Location> {
        w.role.id_property().map(|_| self.locations.at(&w.id))
    }

    /// The component that the last occurrence of `path` places.
    pub(crate) fn placed_at(&self, path: &[Value]) -> Option<&Part> {
        let occurrence = path.last()?.as_i64()?;
        self.parts.values().find(|p| p.occurrences.iter().any(|(o, _)| *o == occurrence))
    }

    /// Which of the enclosure, the door and the plate have no part.
    pub(crate) fn missing(&self) -> impl Iterator<Item = Role> {
        Role::CABINET.into_iter().filter(|role| self.wanted.iter().any(|w| w.role == *role && self.parts_of(w).is_empty()))
    }

    /// What `p` is, if it is anything of this panel.
    fn wanted_of(&self, p: &Part) -> Option<&Wanted> {
        self.wanted.iter().find(|w| self.is(p, w))
    }

    /// The components of this cabinet assigned as `role`, one that several can have.
    pub(crate) fn runs_of(&self, role: Role) -> Vec<&Part> {
        self.parts.values().filter(|p| p.role == Some(role) && self.is_run(p)).collect()
    }

    /// Whether `p` holds rails or trunking of this cabinet.
    fn is_run(&self, p: &Part) -> bool {
        p.role.is_some_and(Role::is_runs) && p.enclosure.as_deref() == Some(&self.enclosure)
    }

    /// The parts that are of another cabinet, or a device the export does not hold.
    fn strays(&self) -> Vec<&Part> {
        self.parts.values().filter(|p| p.role.is_some() && !self.is_run(p) && self.wanted_of(p).is_none()).collect()
    }

    /// Whether `p` is nothing of the panel, so that it can be assigned.
    pub(crate) fn is_free(&self, p: &Part) -> bool {
        self.run_with(p).is_none() && self.wanted_of(p).is_none()
    }

    /// The component assigned as rails or trunking that `p` is or lies in.
    fn run_with<'a>(&'a self, p: &'a Part) -> Option<&'a Part> {
        std::iter::once(p).chain(self.above(p)).find(|q| self.is_run(q))
    }

    /// Whether something assigned lies in `p`.
    fn holds_assigned(&self, p: &Part) -> bool {
        self.parts.values().any(|o| o.role.is_some() && self.above(o).any(|a| a.id == p.id))
    }

    /// Every placement of `part`, as the occurrences from the design down to it.
    pub(crate) fn placements(&self, part: &Part) -> Vec<Vec<i64>> {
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

    /// What to keep of a part that stands turned by `now` as it is assigned: how it would stand had the cabinet not been turned since its plate was
    /// assigned. A plate that takes the place of another goes on from that.
    fn base(&self, now: &Rotation) -> Rotation {
        let plate = self.parts.values().find(|p| p.role == Some(Role::Plate) && p.enclosure.as_deref() == Some(&self.enclosure));
        let since = plate.and_then(|p| Some(cabinet_turn(&self.rotation(p), p.base.as_ref()?)));
        since.map_or(*now, |since| facing::after(&facing::back(&since), now))
    }

    /// What `part` lies in, from the component it is in upwards.
    fn above<'a>(&'a self, part: &'a Part) -> impl Iterator<Item = &'a Part> {
        std::iter::successors(Some(part), |p| self.parts.get(&p.parent).filter(|a| a.id != 0)).skip(1).take(MAX_DEPTH)
    }

    /// What a person or an agent means by `word`: its id, or its tag as the list has it.
    fn find(&self, word: &str) -> Result<&Wanted, Error> {
        if let Some(d) = self.wanted.iter().find(|d| d.id == word) {
            return Ok(d);
        }
        let tagged: Vec<&Wanted> = self.wanted.iter().filter(|d| d.tag.as_deref() == Some(word)).collect();
        match tagged.as_slice() {
            [d] => Ok(d),
            [] => Err(Error::invalid(
                "device",
                format!("`{word}` is no device of this panel: press Import/Refresh, or export the panel again in ECADCraft and import it"),
            )),
            more => Err(Error::invalid("device", format!("{} devices of this panel are tagged `{word}`: give the device's id", more.len()))),
        }
    }

    /// How it stands with something the `parts` are.
    fn standing(&self, parts: &[&Part]) -> Standing {
        match parts {
            [] => Standing::Nothing,
            [p] => match self.placements(p).len() {
                n if n > 1 => Standing::Placed(n),
                _ if !p.has_body => Standing::NoBody,
                _ => Standing::Good,
            },
            _ => Standing::Several,
        }
    }

    /// How many of `of` are assigned, the marks of each, and the one of them all.
    fn counted(&self, of: &[&Wanted]) -> (usize, Vec<Mark>, Mark) {
        let standing: Vec<Standing> = of.iter().map(|w| self.standing(&self.parts_of(w))).collect();
        let marks: Vec<Mark> = standing.iter().map(|s| s.mark()).collect();
        let all = Mark::of_all(&marks);
        (standing.iter().filter(|s| s.is_assigned()).count(), marks, all)
    }

    /// The two lists. Only the groups in `open` show the devices in them.
    fn lists(&self, open: &BTreeSet<String>) -> Lists {
        let devices = self.cabinet_rows().into_iter().chain(self.device_rows(open)).collect();
        Lists { devices, rails: self.rail_rows(), renamed: BTreeSet::new() }
    }

    /// How many of the cabinet's own parts are assigned, those parts, and what is assigned as rails and as trunking.
    fn cabinet_rows(&self) -> Vec<Row> {
        let part = |w: &Wanted| {
            let parts = self.parts_of(w);
            let (name, mark) = (w.short.as_deref().unwrap_or(w.name()).to_string(), self.standing(&parts).mark());
            let side = self.location_of(w).map(|at| at.side);
            Row::Part { id: w.id.clone(), mark, drawn: self.exported_as(w), name, parts: parts.iter().map(|p| p.name.clone()).collect(), side }
        };
        let is_fitted = |w: &&Wanted| w.role == Role::FittedPlate;
        let runs = |(role, pieces): (Role, usize)| {
            let parts = self.runs_of(role);
            let located = Spread::of(parts.iter().map(|p| p.location.side));
            Row::Runs { id: role.word(), name: role.name(), parts: parts.len(), pieces, located }
        };
        let own: Vec<&Wanted> = self.wanted.iter().filter(|w| w.role != Role::Device).collect();
        let (done, _, mark) = self.counted(&own);
        let heading = Row::Cabinet { mark, done, all: own.len() };
        let (fitted, own): (Vec<&Wanted>, Vec<&Wanted>) = own.into_iter().partition(is_fitted);
        let runs = Role::RUNS.into_iter().zip(self.pieces).map(runs);
        std::iter::once(heading).chain(own.into_iter().map(part)).chain(runs).chain(fitted.into_iter().map(part)).collect()
    }

    fn rail_rows(&self) -> Vec<Row> {
        if self.rails.is_empty() { vec![Row::NoRails] } else { self.rails.iter().map(rail_row).collect() }
    }

    /// How many devices are assigned, the devices by the letter codes of their tags, and last the parts that are of nothing here.
    fn device_rows(&self, open: &BTreeSet<String>) -> Vec<Row> {
        let mut groups: BTreeMap<String, Vec<&Wanted>> = BTreeMap::new();
        for w in &self.wanted {
            if let Some(group) = w.group() {
                groups.entry(group).or_default().push(w);
            }
        }
        let devices: Vec<&Wanted> = groups.values().flatten().copied().collect();
        let (done, _, mark) = self.counted(&devices);
        let mut rows = vec![Row::Total { mark, done, all: devices.len() }];
        for (name, mut of) in groups {
            of.sort_by(|a, b| in_order(a.name(), b.name()));
            let (is_open, (done, marks, mark)) = (open.contains(&name), self.counted(&of));
            let side = |w: &Wanted| self.location_of(w).unwrap_or(Location::PLATE).side;
            rows.push(Row::Group { name, is_open, mark, done, all: of.len(), located: Spread::of(of.iter().map(|w| side(w))) });
            let item = |(w, mark): (&&Wanted, Mark)| Row::Item {
                id: w.id.clone(),
                mark,
                drawn: self.exported_as(w),
                name: w.name().into(),
                part_number: w.part_number.clone(),
                side: side(w),
            };
            rows.extend(of.iter().zip(marks).filter(|_| is_open).map(item));
        }
        let strays = self.strays();
        if !strays.is_empty() {
            let is_open = open.contains(list::STRAYS);
            rows.push(Row::Group { name: list::STRAYS.into(), is_open, mark: Mark::Half, done: 0, all: strays.len(), located: Spread::Nowhere });
            rows.extend(strays.into_iter().filter(|_| is_open).map(|p| Row::Stray { component: p.id, name: p.name.clone() }));
        }
        rows
    }

    /// How the next `export` draws `w`, as far as is known: nothing of what is not exported, or as its size alone.
    fn exported_as(&self, w: &Wanted) -> Option<Drawn> {
        let parts = self.parts_of(w);
        let one = parts.first().filter(|_| !matches!(w.role, Role::Enclosure | Role::FittedPlate) && self.standing(&parts).is_assigned())?;
        Some(if self.too_many_lines.contains(&w.id) { Drawn::Outline } else { one.drawn_as() })
    }

    /// How it stands with the devices and the cabinet, and what is wrong, if anything.
    fn state(&self) -> State {
        let of: Vec<(&Wanted, Standing)> = self.wanted.iter().map(|w| (w, self.standing(&self.parts_of(w)))).collect();
        let mut wrong: Vec<String> = Vec::new();
        let twice: Vec<&str> = of.iter().filter(|(_, s)| matches!(s, Standing::Several | Standing::Placed(_))).map(|(w, _)| w.name()).collect();
        if !twice.is_empty() {
            let verb = if twice.len() == 1 { "is" } else { "are" };
            wrong.push(format!(
                "{} {verb} in 3D more than once: click the row, select the right part and press Assign/Unassign.",
                named(twice.into_iter())
            ));
        }
        let strays = self.strays();
        if !strays.is_empty() {
            let (noun, verb) = if strays.len() == 1 { ("part", "is") } else { ("parts", "are") };
            wrong.push(format!("{} {noun} {verb} assigned to nothing of this export: assign or unassign {}.", strays.len(), quoted(&strays)));
        }
        let devices: Vec<&Wanted> = self.wanted.iter().filter(|w| w.role == Role::Device).collect();
        let mut count = format!("{} of {} devices assigned.", self.counted(&devices).0, devices.len());
        let of_cabinet = of.iter().filter(|(w, _)| w.role != Role::Device && self.parts_of(w).is_empty());
        let missing: Vec<&str> = of_cabinet.map(|(w, _)| w.name()).collect();
        if !missing.is_empty() {
            count = format!("{count} Not assigned of the cabinet: {}.", missing.join(", "));
        }
        State { count, wrong: wrong.join(" ") }
    }
}

fn rail_row(r: &Rail) -> Row {
    let size = format!("{}, {}", r.profile(), r.length());
    Row::Rail { id: r.run.id.clone(), name: r.name.clone(), size, side: r.run.side }
}

/// How it stands with one thing of the panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Standing {
    /// It has no part.
    Nothing,
    Good,
    /// Its part has nothing in it yet.
    NoBody,
    /// Its part is in the design this many times.
    Placed(usize),
    /// More than one part is it.
    Several,
}

impl Standing {
    /// Whether `export` takes it.
    fn is_assigned(self) -> bool {
        matches!(self, Standing::Good | Standing::NoBody)
    }

    fn mark(self) -> Mark {
        match self {
            Standing::Nothing => Mark::Empty,
            Standing::Good => Mark::Full,
            Standing::NoBody | Standing::Placed(_) | Standing::Several => Mark::Half,
        }
    }
}

impl Part {
    fn is_device(&self) -> bool {
        self.role == Some(Role::Device)
    }

    /// How `export` is to draw it.
    fn drawn_as(&self) -> Drawn {
        let without = if self.is_device() { Drawn::Detailed } else { Drawn::Outline };
        self.drawn.as_deref().and_then(Drawn::of_word).unwrap_or(without)
    }
}

/// Fill the panels with their lists.
///
/// # Errors
/// Whatever SolidCraft refuses.
pub(crate) fn fill(host: &mut dyn Host, l: &Links) -> Result<(), Error> {
    let row = pick::kept(host)?.pick.and_then(|p| named_by(l, &p.row).ok());
    let located = row.and_then(|s| Some(Located { name: s.name().to_string(), side: s.side(l)? }));
    let missing = l.missing().map(|r| r.word().to_string()).collect();
    pick::change(host, |k| (k.located, k.missing) = (located, missing))?;
    let kept = pick::kept(host)?;
    let lists = Lists { renamed: kept.renamed, ..l.lists(&kept.open) };
    host.show(&lists);
    Ok(())
}

/// Fill the panels from the design as it is now, as [`fill`] does, or, while no panel is imported, the devices' with the panels waiting.
///
/// # Errors
/// As [`read`].
pub(crate) fn show(host: &mut dyn Host) -> Result<Value, Error> {
    let document = record::document(host)?;
    match record::held(&document) {
        Held::Panel(panel) => {
            let l = read(host, &document, &panel)?;
            fill(host, &l)?;
            Ok(l.reply())
        }
        Held::Older => {
            let said = format!("{}.", capital(record::OLDER));
            host.show(&Lists::of_devices(Vec::new()));
            Ok(json!({"said": said}))
        }
        Held::Earlier(_) => {
            host.show(&Lists::of_devices(Vec::new()));
            Ok(json!({"said": format!("{}.", capital(record::EARLIER))}))
        }
        Held::Nothing => waiting::show(host),
    }
}

/// `s` as a sentence begins.
fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|first| first.to_uppercase().chain(c).collect()).unwrap_or_default()
}

impl Links {
    /// The list for an agent.
    fn reply(&self) -> Value {
        let row = |w: &Wanted| {
            let parts = self.parts_of(w);
            let of: Vec<Value> = parts.iter().map(|p| json!({"component": p.id, "name": p.name, "placements": self.placements(p).len()})).collect();
            let located = self.location_of(w);
            json!({
                "located": located.map(|l| l.side.word()), "located_by_hand": located.map(|l| l.is_by_hand),
                "id": w.id, "tag": w.tag, "description": w.description, "part_number": w.part_number, "location": w.location,
                "assigned": self.standing(&parts).is_assigned(), "drawn": self.exported_as(w).map(Drawn::word), "too_many_lines": self.too_many_lines.contains(&w.id), "parts": of
            })
        };
        let (cabinet, devices): (Vec<&Wanted>, Vec<&Wanted>) = self.wanted.iter().partition(|w| w.role != Role::Device);
        let strays: Vec<Value> = self.strays().iter().map(|p| json!({"component": p.id, "name": p.name, "device": p.device})).collect();
        let rail = |r: &Rail| json!({"id": r.run.id, "name": r.name, "face": r.run.side.word(), "profile": r.run.word, "length": r.length(), "bodies": r.run.bodies});
        let runs = |role: Role| {
            let of: Vec<Value> = self
                .runs_of(role)
                .iter()
                .map(|p| json!({"component": p.id, "name": p.name, "located": p.location.side.word(), "located_by_hand": p.location.is_by_hand}))
                .collect();
            json!({"id": role.word(), "parts": of})
        };
        let State { count, wrong } = self.state();
        json!({
            "runs": Role::RUNS.map(runs),
            "cabinet": cabinet.into_iter().map(row).collect::<Vec<_>>(), "devices": devices.into_iter().map(row).collect::<Vec<_>>(),
            "rails": self.rails.iter().map(rail).collect::<Vec<_>>(), "not_in_export": strays, "wrong": wrong, "said": format!("{count} {wrong}").trim_end()
        })
    }
}

/// What the notice says of it as a whole.
struct State {
    /// How many devices are assigned and what of the cabinet is not, in whole sentences.
    count: String,
    /// What is wrong, in whole sentences, or nothing.
    wrong: String,
}

/// What a row or an agent names.
pub(crate) enum Subject<'a> {
    Wanted(&'a Wanted),
    /// A part of nothing here, by its row.
    Stray(&'a Part),
    /// The row of the rails or of the trunking.
    Runs(Role),
    Rail(&'a Rail),
}

impl<'a> Subject<'a> {
    pub(crate) fn name(&self) -> &'a str {
        match self {
            Subject::Wanted(w) => w.name(),
            Subject::Stray(p) => &p.name,
            Subject::Runs(role) => role.name(),
            Subject::Rail(r) => &r.name,
        }
    }

    /// The group its row is in, if it is in one.
    pub(crate) fn group(&self) -> Option<String> {
        match self {
            Subject::Wanted(w) => w.group(),
            Subject::Stray(_) => Some(list::STRAYS.into()),
            Subject::Runs(_) | Subject::Rail(_) => None,
        }
    }

    /// Where it is located, for a device, a fitted plate and a rail.
    fn side(&self, l: &Links) -> Option<Side> {
        match self {
            Subject::Wanted(w) => l.location_of(w).map(|at| at.side),
            Subject::Rail(r) => Some(r.run.side),
            Subject::Runs(role) => l.runs_of(*role).first().map(|p| p.location.side),
            Subject::Stray(_) => None,
        }
    }

    /// What is wrong with how it is assigned.
    pub(crate) fn trouble(&self, l: &Links) -> Option<String> {
        let Subject::Wanted(w) = self else { return None };
        let parts = l.parts_of(w);
        let one = parts.first()?;
        match l.standing(&parts) {
            Standing::Several => Some(format!("It is on {} parts, {}: select the right one and press Assign/Unassign.", parts.len(), quoted(&parts))),
            Standing::Placed(n) => {
                Some(format!("`{}` is in the design {n} times: delete the others, or make this one independent (Paste New).", one.name))
            }
            // `goto` says that there is nothing to see.
            Standing::NoBody | Standing::Nothing | Standing::Good => None,
        }
    }

    /// What ECAD says of it, its part and how it is drawn, for the person who clicked it.
    pub(crate) fn about(&self, l: &Links) -> String {
        let w = match self {
            Subject::Wanted(w) => w,
            Subject::Stray(_) => return String::new(),
            Subject::Runs(role) => {
                let of = l.runs_of(*role);
                let each: Vec<String> = of.iter().map(|p| format!("`{}` {}", p.name, location::on(p.location.side))).collect();
                let what = if of.is_empty() { "nothing is assigned yet".into() } else { named(each.iter().map(String::as_str)) };
                return format!("{}: {what}.", role.name());
            }
            Subject::Rail(r) => {
                let by = l.placed_at(&r.run.assigned).map_or("", |p| p.location.by());
                return format!("{}: {} mm, {} mm long, located {}{by}.", r.name, r.profile(), r.length(), location::on(r.run.side));
            }
        };
        let drawn = l.exported_as(w).map(|drawn| match drawn {
            Drawn::Detailed => "Exported in detail.".to_string(),
            Drawn::Outline if l.parts_of(w).first().is_some_and(|p| p.drawn_as() == Drawn::Detailed) => {
                format!("Exported as an outline: {TOO_MANY_LINES}.")
            }
            Drawn::Outline => "Exported as an outline.".to_string(),
        });
        let part = match l.parts_of(w).as_slice() {
            [p] => format!("Its part is `{}`.", p.name),
            _ => String::new(),
        };
        let located = l.location_of(w).map(|at| format!("Located {}{}.", location::on(at.side), at.by()));
        let said = [w.about(), part, drawn.unwrap_or_default(), located.unwrap_or_default()];
        said.into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" ")
    }

    /// Whether its lines were too many to read at the last `export`.
    fn has_too_many_lines(&self, l: &Links) -> bool {
        matches!(self, Subject::Wanted(w) if l.too_many_lines.contains(&w.id))
    }

    pub(crate) fn parts(&self, l: &'a Links) -> Vec<&'a Part> {
        match self {
            Subject::Wanted(w) => l.parts_of(w),
            Subject::Stray(p) => vec![*p],
            Subject::Runs(role) => l.runs_of(*role),
            Subject::Rail(_) => Vec::new(),
        }
    }
}

/// The row last clicked, or that an agent went to, and what is kept of it.
///
/// # Errors
/// `invalid-input` with none, or one that is no longer there.
pub(crate) fn picked<'a>(host: &mut dyn Host, l: &'a Links) -> Result<(Subject<'a>, Pick), Error> {
    let kept = pick::kept(host)?.pick.ok_or_else(|| Error::invalid("device", "no device is picked: click one in the list first"))?;
    Ok((named_by(l, &kept.row)?, kept))
}

/// The row picked, for a button that is for devices and the parts of the cabinet, or a refusal that ends in `why`.
///
/// # Errors
/// `invalid-input` for a rail; as [`picked`].
fn picked_part<'a>(host: &mut dyn Host, l: &'a Links, why: &str) -> Result<(Subject<'a>, Pick), Error> {
    match picked(host, l)? {
        (Subject::Rail(r), _) => Err(Error::invalid("device", format!("{} is a rail and no device, so {why}", r.name))),
        of => Ok(of),
    }
}

/// What `named` is: a row's id, a device's tag or a rail's name.
///
/// # Errors
/// `invalid-input` for one that is not there.
pub(crate) fn named_by<'a>(l: &'a Links, named: &str) -> Result<Subject<'a>, Error> {
    if let Some(id) = named.strip_prefix(RAIL_ROW) {
        let rail = l.rails.iter().find(|r| r.run.id == id);
        return rail.map(Subject::Rail).ok_or_else(|| Error::invalid("row", "that rail is no longer in the design: press Import/Refresh"));
    }
    if let Some(role) = Role::RUNS.into_iter().find(|r| r.word() == named) {
        return Ok(Subject::Runs(role));
    }
    match named.strip_prefix(PART_ROW) {
        Some(id) => {
            let part = id.parse().ok().and_then(|id: i64| l.parts.get(&id)).filter(|p| p.role.is_some() && !l.is_run(p));
            let part =
                part.ok_or_else(|| Error::invalid("row", "that part is no longer in the design or is nothing of a panel now: press Import/Refresh"))?;
            Ok(l.wanted_of(part).map_or(Subject::Stray(part), Subject::Wanted))
        }
        None => match (l.find(named), l.rails.iter().find(|r| r.name == named)) {
            (Err(_), Some(r)) => Ok(Subject::Rail(r)),
            (found, _) => found.map(Subject::Wanted),
        },
    }
}

/// What is selected in 3D, as the one component it stands for.
pub(crate) enum Selected<'a> {
    Nothing,
    /// It stands for no one component, in words.
    Unfit(String),
    /// The component, and the one at the top of what it lies in when only a piece of that was selected.
    One(&'a Part, Option<&'a Part>),
}

/// The component a picked body of `part` stands for: the device, the rails or the trunking it lies in, or `part` with the outermost component
/// above it that holds nothing of the panel yet, as a model of several components does and the whole cabinet soon does not.
fn holder<'a>(l: &'a Links, part: &'a Part) -> (&'a Part, Option<&'a Part>) {
    if part.role.is_some() {
        return (part, None);
    }
    let mut top = None;
    for p in l.above(part) {
        match p.role {
            Some(Role::Device | Role::Rails | Role::Trunking | Role::FittedPlate) => return (p, None),
            Some(_) => break,
            None if l.holds_assigned(p) => break,
            None => top = Some(p),
        }
    }
    (part, top)
}

/// Components, each with the one at the top of what it lies in when only a piece of that was selected.
pub(crate) type Chosen<'a> = Vec<(&'a Part, Option<&'a Part>)>;

/// The component that something selected in `part` stands for, `is_whole` when that is `part` itself and not a body of it; or in words why there
/// is none.
pub(crate) fn stands_for<'a>(l: &'a Links, part: &'a Part, is_whole: bool) -> Result<(&'a Part, Option<&'a Part>), &'static str> {
    if part.id == 0 || !is_whole && part.role.is_none() && l.holds_assigned(part) {
        return Err(
            "the body selected is in no component of its own: right-click it, make a component of it (Create Components from Bodies), and select that",
        );
    }
    // A piece of a linked design cannot carry anything of its own.
    Ok(match part.link.and_then(|id| l.parts.get(&id)) {
        Some(whole) => (whole, None),
        None if is_whole => (part, None),
        None => holder(l, part),
    })
}

/// All that is selected in 3D, as the components it stands for, or in words why it stands for none.
///
/// # Errors
/// Whatever the command refuses.
pub(crate) fn selected_all<'a>(host: &mut dyn Host, l: &'a Links) -> Result<Result<Chosen<'a>, String>, Error> {
    let reply = host.run("selection.get", &json!({}))?;
    let mut found: Chosen = Vec::new();
    for item in list(&reply["items"]) {
        let Some(part) = item["component"]["id"].as_i64().and_then(|id| l.parts.get(&id)) else {
            return Ok(Err("what is selected is not a part: select a component, or a body or face of one".into()));
        };
        let one = match stands_for(l, part, item["kind"] == "occurrence") {
            Ok(one) => one,
            Err(why) => return Ok(Err(why.into())),
        };
        if !found.iter().any(|(p, _)| p.id == one.0.id) {
            found.push(one);
        }
    }
    Ok(Ok(found))
}

/// What is selected in 3D, for a row that one component is.
///
/// # Errors
/// Whatever the command refuses.
pub(crate) fn selected<'a>(host: &mut dyn Host, l: &'a Links) -> Result<Selected<'a>, Error> {
    let found = match selected_all(host, l)? {
        Ok(found) => found,
        Err(why) => return Ok(Selected::Unfit(why)),
    };
    Ok(match found.as_slice() {
        [] => Selected::Nothing,
        [(p, top)] => Selected::One(p, *top),
        more => {
            Selected::Unfit(format!("{} parts are selected ({}): select one", more.len(), quoted(&more.iter().map(|(p, _)| *p).collect::<Vec<_>>())))
        }
    })
}

/// `chosen` as a sentence begins: ```A`, `B` are``.
pub(crate) fn are(chosen: &Chosen) -> String {
    let parts: Vec<&Part> = chosen.iter().map(|(p, _)| *p).collect();
    format!("{} {}", quoted(&parts), if parts.len() == 1 { "is" } else { "are" })
}

/// `it` for one, `them` for more.
pub(crate) fn it(n: usize) -> &'static str {
    if n == 1 { "it" } else { "them" }
}

/// What a press does to the components selected, for a row that several can be.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Press {
    Assign,
    Unassign,
    /// Take them off when all are the row's already, else assign those that are not.
    Either,
}

/// What to do with nothing selected in 3D, for a row that one component is.
fn select_one(w: &Wanted) -> String {
    format!("nothing is selected in 3D: select the part that is {}, click {0} in Devices and press Assign/Unassign", w.name())
}

/// As [`select_one`], for a row that several can be.
fn select_each(role: Role) -> String {
    let (name, word) = (role.name(), role.word());
    format!("nothing is selected in 3D: select each component that holds {word}, click {name} in Devices and press Assign/Unassign")
}

/// The reply to the person's button that did nothing, as `why` says. The run succeeds, as SolidCraft shows one that fails as a fault, in a red
/// banner. An agent goes by `done`.
fn not_done(why: &str) -> Value {
    let message = format!("{}.", why.replacen('n', "N", 1));
    json!({"done": false, "changed": false, "reason": why, "message": message})
}

/// Assign the components selected in 3D as `role`, one that several can have, or take them off.
///
/// # Errors
/// `invalid-input` with nothing selected that fits; `unsupported` for a component that is something else of the panel; whatever a command refuses.
fn press_runs(host: &mut dyn Host, l: &Links, role: Role, press: Press) -> Result<Value, Error> {
    let name = role.name();
    let chosen = selected_all(host, l)?.map_err(|why| Error::invalid("component", why))?;
    let is_in = |p: &Part| p.role == Some(role) && l.is_run(p);
    let is_off = press == Press::Unassign || press == Press::Either && !chosen.is_empty() && chosen.iter().all(|(p, _)| is_in(p));
    let of: Vec<&Part> = match (is_off, chosen.is_empty()) {
        (true, true) => l.runs_of(role),
        (true, false) => chosen.iter().map(|(p, _)| *p).filter(|p| is_in(p)).collect(),
        (false, true) if press == Press::Either => return Ok(not_done(&select_each(role))),
        (false, true) => return Err(Error::invalid("component", select_each(role))),
        (false, false) => chosen.iter().map(|(p, _)| *p).filter(|p| !is_in(p)).collect(),
    };
    if !is_off {
        for p in &of {
            check_run(l, p, role)?;
        }
    }
    for p in &of {
        if is_off {
            unlink(host, p)?;
        } else {
            let properties = role_of(l, role, None);
            host.run("component.metadata.set", &json!({"component": p.id, "properties": properties}))?;
        }
    }
    pick::change(host, |k| k.used = of.iter().map(|p| p.id).collect())?;
    let (verb, stay) = if of.len() == 1 { ("is", "It stays") } else { ("are", "They stay") };
    let words = match (is_off, of.is_empty()) {
        (true, true) => format!("Nothing selected is assigned as {name}, so there is nothing to unassign."),
        (true, false) => format!("{} {verb} not assigned as {name} any more. {stay} as before in 3D.", quoted(&of)),
        (false, true) => format!("{} assigned as {name} already.", are(&chosen)),
        (false, false) => {
            let each = if role == Role::Rails { "a rail" } else { "a piece of trunking" };
            let empty: Vec<&Part> = of.iter().copied().filter(|p| !p.has_body).collect();
            let none = if empty.is_empty() { String::new() } else { format!(" No body yet in {}.", quoted(&empty)) };
            format!("{} {verb} assigned as {name}: each body in {} is {each}.{none}", quoted(&of), it(of.len()))
        }
    };
    Ok(json!({"row": role.word(), "components": of.iter().map(|p| p.id).collect::<Vec<_>>(), "changed": !of.is_empty(), "message": words}))
}

/// Refuse to have `p` as `role` when it is something of the panel, or holds or lies in something that is.
fn check_run(l: &Links, p: &Part, role: Role) -> Result<(), Error> {
    let above = l.above(p).find(|a| a.role.is_some_and(|r| r.id_property().is_some() || r.is_runs()));
    let is = l.wanted_of(p).map(Wanted::name).or(p.role.filter(|_| l.is_run(p)).map(Role::name));
    let why = if let Some(is) = is {
        format!("is assigned as {is}: unassign it there first")
    } else if let Some(a) = above {
        format!("lies in `{}`, which is assigned already", a.name)
    } else if l.holds_assigned(p) {
        format!("holds other parts of the panel: select only the component that holds {}", role.word())
    } else {
        return Ok(());
    };
    Err(Error::Unsupported(format!("`{}` {why}", p.name)))
}

/// The properties that make a component `role` and nothing else.
fn role_of(l: &Links, role: Role, drawn: Option<&str>) -> Value {
    json!({
        "ecad.role": role.word(), "ecad.enclosure": l.enclosure, "ecad.device": null, "ecad.plate": null, "ecad.turn": null, "ecad.base": null,
        DRAWN: drawn,
    })
}

fn unlink(host: &mut dyn Host, part: &Part) -> Result<(), Error> {
    let none: serde_json::Map<String, Value> = LINK_PROPERTIES.iter().map(|k| ((*k).to_string(), Value::Null)).collect();
    host.run("component.metadata.set", &json!({"component": part.id, "properties": none})).map(|_| ())
}

/// The properties that make a component, turned as `now`, the part of `w`.
fn link_of(l: &Links, w: &Wanted, now: &Rotation, drawn: Option<&str>) -> Value {
    let mut p = role_of(l, w.role, drawn);
    if let Some(key) = w.role.id_property() {
        p[key] = json!(w.id);
    }
    if w.role == Role::Device {
        // Its turn is counted from how it stands now, which is how ECAD has it now.
        p["ecad.turn"] = json!(w.turn.map(|t| t.to_string()));
    }
    if matches!(w.role, Role::Device | Role::Plate) {
        p["ecad.base"] = json!(rotation_text(&l.base(now)));
    }
    p
}

/// The properties of a part made for `w` as it is, not turned.
pub(crate) fn link_as_made(l: &Links, w: &Wanted) -> Value {
    link_of(l, w, &NOT_TURNED, None)
}

/// Forget that the lines of the parts that `of` had were too many to read.
fn forget_views(host: &mut dyn Host, l: &Links, of: &[Option<&Wanted>]) -> Result<(), Error> {
    let of: Vec<&str> = of.iter().flatten().map(|w| w.id.as_str()).filter(|id| l.too_many_lines.contains(*id)).collect();
    if of.is_empty() {
        return Ok(());
    }
    let mut document = record::document(host)?;
    for id in of {
        kept::forget(&mut document, id);
    }
    host.run("storage.set", &json!({"document": document})).map(|_| ())
}

fn link(host: &mut dyn Host, l: &Links, w: &Wanted, part: &Part, drawn: Option<&str>) -> Result<(), Error> {
    let properties = link_of(l, w, &l.rotation(part), drawn);
    host.run("component.metadata.set", &json!({"component": part.id, "properties": properties})).map(|_| ())
}

/// Refuse to give a row that was dealt with another part than it was dealt with, until it is clicked again.
fn check_chosen(subject: &Subject, pick: &Pick, chosen: &Selected) -> Result<(), Error> {
    let is_another = matches!(chosen, Selected::One(p, _) if !pick.done.is_empty() && !pick.done.contains(&p.id));
    if !is_another {
        return Ok(());
    }
    let name = subject.name();
    Err(Error::invalid("device", format!("{name} was dealt with just now: click it again to change it, or the device that the part selected is")))
}

/// Why a rail has no part.
const NOT_ASSIGNED: &str = "nothing is assigned to it: click the device in the list";

/// Make `part` the one that is `role`, a part of the cabinet itself. The row picked stays picked. What was done, in words.
///
/// # Errors
/// `unsupported` for a component that is something of the panel already, or is placed more than once; whatever a command refuses.
pub(crate) fn assign_cabinet(host: &mut dyn Host, l: &Links, role: Role, (part, top): (&Part, Option<&Part>)) -> Result<String, Error> {
    let name = role.name();
    if !l.is_free(part) {
        let is = l.wanted_of(part).map_or("rails or trunking", Wanted::name);
        return Err(Error::Unsupported(format!("`{}` is {is} already: pick the part that is the {}", part.name, name.to_lowercase())));
    }
    let before = pick::kept(host)?.pick;
    let done = assign_to(host, l, &named_by(l, role.word())?, Selected::One(part, top))?;
    pick::change(host, |k| k.pick = before)?;
    Ok(done["message"].as_str().unwrap_or_default().to_string())
}

/// `assign`: make the component selected in 3D the part of the row picked.
///
/// # Errors
/// `invalid-input` when no row is picked, not exactly one component is selected, or it is another than the row was dealt with
/// since its click; `unsupported` for a component that holds rails or trunking or is placed more than once; whatever a command refuses. The rows
/// Rails and Trunking take several.
pub(crate) fn assign(host: &mut dyn Host) -> Result<Value, Error> {
    let l = links(host)?;
    let (subject, kept) = picked_part(host, &l, NOT_ASSIGNED)?;
    if let Subject::Runs(role) = subject {
        return press_runs(host, &l, role, Press::Assign);
    }
    let chosen = selected(host, &l)?;
    check_chosen(&subject, &kept, &chosen)?;
    assign_to(host, &l, &subject, chosen)
}

/// `assign-unassign`: take the row picked off its part when that is what is selected or nothing is, else assign the part selected to it.
/// With nothing selected for a row that has no part it does nothing and says so ([`not_done`]).
///
/// # Errors
/// As [`assign`].
pub(crate) fn assign_or_unassign(host: &mut dyn Host) -> Result<Value, Error> {
    let l = links(host)?;
    let (subject, kept) = picked_part(host, &l, NOT_ASSIGNED)?;
    if let Subject::Runs(role) = subject {
        return press_runs(host, &l, role, Press::Either);
    }
    let parts = subject.parts(&l);
    let mut chosen = selected(host, &l)?;
    check_chosen(&subject, &kept, &chosen)?;
    let is_off = match &chosen {
        Selected::Nothing => !parts.is_empty(),
        // Of several, the one selected is the one to keep.
        Selected::One(p, _) => parts.len() == 1 && parts.iter().any(|q| q.id == p.id),
        Selected::Unfit(_) => false,
    };
    if is_off {
        let reply = unassign_from(host, &l, &subject)?;
        pick::keep(host, Pick { done: parts.iter().map(|p| p.id).collect(), ..kept })?;
        return Ok(reply);
    }
    // The part just taken off, if it is still there and nothing else.
    if matches!(chosen, Selected::Nothing)
        && let [id] = kept.done.iter().collect::<Vec<_>>()[..]
        && let Some(p) = l.parts.get(id).filter(|p| l.is_free(p))
    {
        chosen = Selected::One(p, None);
    }
    if let (Selected::Nothing, Subject::Wanted(w)) = (&chosen, &subject) {
        return Ok(not_done(&select_one(w)));
    }
    if let Selected::One(p, _) = &chosen
        && let Some(other) = l.wanted_of(p)
        && parts.is_empty()
        && pick::kept(host)?.used.contains(&p.id)
    {
        return Err(Error::invalid(
            "component",
            format!(
                "`{}` is the part of {} and still selected from before: select the part that is {}, or unassign {1} first",
                p.name,
                other.name(),
                subject.name()
            ),
        ));
    }
    assign_to(host, &l, &subject, chosen)
}

/// Make `chosen` the part of `subject`.
fn assign_to(host: &mut dyn Host, l: &Links, subject: &Subject, chosen: Selected) -> Result<Value, Error> {
    let w = match subject {
        Subject::Wanted(w) => *w,
        Subject::Stray(_) | Subject::Runs(_) | Subject::Rail(_) => {
            return Err(Error::invalid("row", "this row is a part that is nothing of this export: click the device it should be"));
        }
    };
    let (part, top) = match chosen {
        Selected::One(p, top) => (p, top),
        Selected::Nothing => return Err(Error::invalid("component", select_one(w))),
        Selected::Unfit(why) => return Err(Error::invalid("component", why)),
    };
    if let Some(run) = l.run_with(part) {
        let row = run.role.map_or("", Role::name);
        return Err(Error::Unsupported(format!(
            "`{}` is or lies in `{}`, which is assigned as {row}: click {row} in Devices and press Assign/Unassign to take it off there first",
            part.name, run.name
        )));
    }
    let places = l.placements(part).len();
    if places > 1 {
        return Err(Error::Unsupported(format!(
            "`{}` is in the design {places} times, and {} is one part: delete the others, or make this one independent (Paste New), and assign again",
            part.name,
            w.name()
        )));
    }
    let others: Vec<&Part> = l.parts_of(w).into_iter().filter(|p| p.id != part.id).collect();
    let before = l.wanted_of(part);
    pick::change(host, |k| {
        k.pick = Some(Pick { row: w.id.clone(), done: BTreeSet::from([part.id]) });
        k.used = BTreeSet::from([part.id]);
    })?;
    if others.is_empty() && before.is_some_and(|b| b.id == w.id) {
        let how = "to change it, click the device, select the other part in 3D and press Assign/Unassign";
        return Ok(
            json!({"device": w.id, "component": part.id, "changed": false, "message": format!("{} is `{}` already; {how}.", w.name(), part.name)}),
        );
    }
    for p in &others {
        unlink(host, p)?;
    }
    forget_views(host, l, &[Some(w), before])?;
    // The way it is drawn goes with the device.
    link(host, l, w, part, others.first().and_then(|p| p.drawn.as_deref()))?;
    let mut words = format!("{} assigned to `{}`.", w.name(), part.name);
    if let Some(top) = top {
        words.push_str(&format!(
            " That part lies inside `{}`: to assign all of it, select it in the Browser, click {} and press Assign/Unassign.",
            top.name,
            w.name()
        ));
    }
    if !part.has_body {
        words.push_str(" It has no body yet, so it is not drawn.");
    }
    if !others.is_empty() {
        words.push_str(&format!(" {} {} not assigned any more.", quoted(&others), if others.len() == 1 { "is" } else { "are" }));
    }
    match before.filter(|b| b.id != w.id) {
        Some(b) if l.parts_of(b).len() == 1 => words.push_str(&format!(" It was {}, which has no part now.", b.name())),
        Some(b) => words.push_str(&format!(" It was {} before.", b.name())),
        None => {}
    }
    Ok(json!({"device": w.id, "component": part.id, "changed": true, "message": words}))
}

/// `auto-assign`: assign all that has no part to the component called as it is.
///
/// # Errors
/// Whatever a command refuses.
pub(crate) fn auto_assign(host: &mut dyn Host) -> Result<Value, Error> {
    let l = links(host)?;
    let open: Vec<&Wanted> = l.wanted.iter().filter(|w| l.parts_of(w).is_empty()).collect();
    // Two devices with one tag cannot be told apart by a name.
    let is_only = |w: &Wanted| open.iter().filter(|o| o.name() == w.name()).count() == 1;
    let (mut done, mut none, mut several) = (Vec::new(), Vec::new(), Vec::new());
    for w in &open {
        let is_called = |p: &&Part| {
            let name = placed(&p.name);
            if w.role == Role::Device { name == w.name() } else { name.eq_ignore_ascii_case(w.name()) }
        };
        let fit: Vec<&Part> = l.parts.values().filter(|p| p.id != 0 && p.role.is_none() && p.link.is_none()).filter(is_called).collect();
        match fit.as_slice() {
            [] => none.push(w.name()),
            [p] if is_only(w) && l.placements(p).len() == 1 => {
                forget_views(host, &l, &[Some(w)])?;
                link(host, &l, w, p, None)?;
                done.push(w.name());
            }
            _ => several.push(w.name()),
        }
    }
    let some = |names: &[&str]| some_of(names.iter().copied(), MAX_REPORTED);
    let mut words = match done.as_slice() {
        [] if open.is_empty() => "Everything in the list has a part already.".to_string(),
        [] => "Nothing could be assigned by its name.".to_string(),
        names => format!("Assigned by name: {}.", some(names)),
    };
    if !none.is_empty() {
        words.push_str(&format!(" No component has the name of {}.", some(&none)));
    }
    if !several.is_empty() {
        words.push_str(&format!(" More than one could be {}, so assign {} by hand.", some(&several), if several.len() == 1 { "it" } else { "them" }));
    }
    Ok(json!({"assigned": done, "no_component": none, "several": several, "changed": !done.is_empty(), "message": words}))
}

/// `unassign`: take the link off the parts of the row picked.
///
/// # Errors
/// `invalid-input` when none is picked; whatever a command refuses.
pub(crate) fn unassign(host: &mut dyn Host) -> Result<Value, Error> {
    let l = links(host)?;
    let (subject, _) = picked_part(host, &l, NOT_ASSIGNED)?;
    if let Subject::Runs(role) = subject {
        return press_runs(host, &l, role, Press::Unassign);
    }
    unassign_from(host, &l, &subject)
}

/// Take the link off the parts of `subject`.
fn unassign_from(host: &mut dyn Host, l: &Links, subject: &Subject) -> Result<Value, Error> {
    let parts = subject.parts(l);
    for p in &parts {
        unlink(host, p)?;
    }
    if let Subject::Wanted(w) = subject {
        forget_views(host, l, &[Some(w)])?;
    }
    let words = match (subject, parts.is_empty()) {
        (Subject::Wanted(w), true) => format!("{} has no part, so there is nothing to unassign.", w.name()),
        (Subject::Wanted(w), false) => {
            format!("{} unassigned. {} {} as it was in 3D.", w.name(), quoted(&parts), if parts.len() == 1 { "stays" } else { "stay" })
        }
        (other, _) => format!("`{}` unassigned. It stays as it was in 3D.", other.name()),
    };
    Ok(json!({"components": parts.iter().map(|p| p.id).collect::<Vec<_>>(), "changed": !parts.is_empty(), "message": words}))
}

/// Why a part is an outline whatever is chosen, and what to do.
const TOO_MANY_LINES: &str =
    "its lines were too many to read; to have them, choose Export to ECADCraft with options in the Plugins menu and give the exchange folder";

/// The row picked, if its part is one that is drawn.
fn drawn_row<'a>(host: &mut dyn Host, l: &'a Links) -> Result<(Subject<'a>, &'a Part), Error> {
    let (subject, _) = picked_part(host, l, "there is nothing to draw: a rail is exported by its place and size")?;
    if matches!(&subject, Subject::Wanted(w) if w.role == Role::Enclosure) {
        return Err(Error::invalid("device", "the enclosure is exported as its size alone, so there is nothing to draw"));
    }
    if matches!(&subject, Subject::Wanted(w) if w.role == Role::FittedPlate) {
        return Err(Error::invalid("device", "a fitted plate is exported by its place and size, so there is nothing to draw"));
    }
    if let Subject::Runs(role) = subject {
        let words = format!("{} of the list is exported by place and size, so there is nothing to draw", role.name());
        return Err(Error::invalid("device", words));
    }
    let first = subject.parts(l).first().copied();
    let part = first.ok_or_else(|| Error::invalid("device", format!("{} has no part, so there is nothing to draw", subject.name())))?;
    Ok((subject, part))
}

/// Have `export` draw what `subject` is as `how`.
fn set_drawn(host: &mut dyn Host, l: &Links, subject: &Subject, how: Drawn) -> Result<Value, Error> {
    let (name, parts) = (subject.name(), subject.parts(l));
    for p in &parts {
        host.run("component.metadata.set", &json!({"component": p.id, "properties": {DRAWN: how.word()}}))?;
    }
    let words = match how {
        Drawn::Outline => format!("Export draws {name} as an outline."),
        Drawn::Detailed if subject.has_too_many_lines(l) => format!("Export still draws {name} as an outline: {TOO_MANY_LINES}."),
        Drawn::Detailed => format!("Export draws {name} in detail."),
    };
    Ok(json!({"components": parts.iter().map(|p| p.id).collect::<Vec<_>>(), "drawn": how.word(), "changed": true, "message": words}))
}

/// `detail-outline`: swap how `export` draws the row picked. One that is an outline as its lines are too many stays so, and is left as chosen.
///
/// # Errors
/// `invalid-input` when none is picked, or it has no part or is not drawn; whatever a command refuses.
pub(crate) fn swap_detail(host: &mut dyn Host) -> Result<Value, Error> {
    let l = links(host)?;
    let (subject, part) = drawn_row(host, &l)?;
    let now = part.drawn_as();
    if now == Drawn::Detailed && subject.has_too_many_lines(&l) {
        let words = format!("{} is exported as an outline: {TOO_MANY_LINES}.", subject.name());
        return Ok(json!({"components": [], "drawn": now.word(), "changed": false, "message": words}));
    }
    set_drawn(host, &l, &subject, now.other())
}

/// `draw-as`: how `export` draws the row picked, by the parameter `as`.
///
/// # Errors
/// `invalid-input` for another word; as [`swap_detail`].
pub(crate) fn draw_as(host: &mut dyn Host, params: &Value) -> Result<Value, Error> {
    let how = params["as"].as_str().and_then(Drawn::of_word).ok_or_else(|| Error::invalid("as", "say `detailed` or `outline`"))?;
    let l = links(host)?;
    let (subject, _) = drawn_row(host, &l)?;
    set_drawn(host, &l, &subject, how)
}
