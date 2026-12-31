//! The entry `put-on-rail`: seat a device on a rail with a joint that slides along it.
//!
//! # Semantics
//! - **The device** is the one the face in Seat is of, or with none the one of the row clicked last. It need not be assigned. **The rail** is the one
//!   picked, or with none the one the device stands at, or else that of the row clicked last. A face of a rail in Seat, with no other rail
//!   picked, is the rail: SolidCraft puts what is selected into the first field.
//! - **How it sits** is said by its seat, a flat face that looks at the rail; its top and its bottom, the faces that rest on the rail's top
//!   edge and on its bottom edge; and two offsets. It is remembered for the part number (`seats`). A seat picked starts it over. Without one, what
//!   is remembered holds, a top or a bottom picked takes the place of both remembered, and an offset given that of its own. With a part number that is known, a
//!   face that does not look at the rail only says which device it is.
//! - The seat goes to the rail's front. The top goes to the rail's top edge or the bottom to its bottom edge; with both, their middle goes to
//!   the rail's middle, and with neither that of the device's box. The top edge of an upright rail is its right one. It is not turned.
//! - Along the rail its middle goes to where the rail was clicked, also when it is on that rail already, or to the nearest place at which it is on the
//!   rail whole. With no rail picked it stays where it is in the same way.
//! - A face that would move a device by more than [`MOST_MM`] off the rail it stands at is a wrong one, and is refused. One that stands
//!   at no rail may come from anywhere.
//! - The joint is SolidCraft's slider with the rail as its first side, which stays. Its limits keep the device on the rail, and its two offsets
//!   are the height and the depth: [`present`] fills the form of a device that is on a rail from them. The joint an earlier run made for the
//!   device is replaced. Any other joint on it is the person's: the run refuses and names it.
//! - Only a rail on the mounting plate or on the door takes a device: one on a wall is refused. Where the device is located is not changed, and is said when the
//!   rail is located elsewhere.
//! - The rails of the plate are grounded when they can move, else a drag could take them along. Those of the door are not: they
//!   could not swing with it.
//! - Everything is measured before and after. A run that moved the device elsewhere than worked out, or moved anything of the cabinet, fails, and
//!   SolidCraft takes back all of it.
//! - The tag of the device goes with it. The tags of others that moved with it are put right by the next click in the list.
//! - It is no long job, for which SolidCraft shows no preview, so it may make 256 commands: what the components say is asked for by assembly, however many
//!   devices there are.
//! - A preview changes nothing of the design: it moves the device as a move that is not captured, and makes no joint. SolidCraft reads the
//!   large imported models again when a preview changes the design, which takes seconds. It measures the device, the rails and what they are on
//!   alone, remembers nothing and says nothing. So it does not see what else would move or what the device overlaps; the run does.
//!
//! Excludes: sliding, which is SolidCraft's own, and butting devices to each other.

use serde_json::{Value, json};

use crate::block::Block;
use crate::design::{self, Built, Design, Place, Placed, World};
use crate::facing::Side;
use crate::links::{self, Links, Subject};
use crate::rails::Rail;
use crate::role::Role;
use crate::seats::{self, Flat, Seat};
use crate::sheet::Sheets;
use crate::{Error, Host, location, pick, tags};

/// How far a device at a rail may be moved in height and depth.
const MOST_MM: f64 = 10.0;
/// How far a part may be from where it should be after the run.
const EXACT_MM: f64 = 0.01;
/// The least move that is told, and the least overlap: what ECADCraft calls one.
const TOLD_MM: f64 = 0.05;
const OVERLAP_MM: f64 = 1.0;

/// The fields of the form that take a face of the device.
const FACES: [&str; 3] = ["seat", "top", "bottom"];
/// What is in the name of each joint made here.
const ON: &str = " on Rail ";

/// The device to be put on a rail.
struct Device<'a> {
    name: String,
    /// Its placement, from the design down.
    path: Vec<Value>,
    part_number: Option<String>,
    /// Its ECAD id and where it is located, for a device of the panel.
    id: Option<String>,
    side: Option<Side>,
    bodies: Vec<&'a Placed>,
    block: Block,
}

/// A rail as the joint takes it.
struct Track {
    /// The axes of the cabinet along it and across it.
    along: usize,
    across: usize,
    /// The place of its front, and the way out of it: -1 towards the front of the cabinet, 1 for one behind the door.
    front: f64,
    out: f64,
    block: Block,
}

impl Track {
    fn of(rail: &Rail, door: Option<&Block>) -> Track {
        let block = rail.run.block.clone();
        let (along, across) = if rail.run.horizontal { (0, 2) } else { (2, 0) };
        let is_behind = rail.is_on_door() && door.is_some_and(|d| block.centre()[1] > d.centre()[1]);
        let (front, out) = if is_behind { (block.max[1], 1.0) } else { (block.min[1], -1.0) };
        Track { along, across, front, out, block }
    }

    /// How far a device seated by `seat` goes in height and in depth to sit here, towards the axes of the cabinet.
    fn off(&self, seat: &Flat, level: f64, how: &Seat) -> [f64; 2] {
        [self.block.centre()[self.across] + how.height - level, self.front + self.out * how.depth - seat.middle[1]]
    }

    /// What its edges are called, the one with the greater place first, and where a face that rests on each looks.
    fn edges(&self) -> [(&'static str, &'static str); 2] {
        if self.across == 2 { [("top edge", "down"), ("bottom edge", "up")] } else { [("right edge", "to the left"), ("left edge", "to the right")] }
    }

    /// A joint's axes here: along the rail, and the way the height counts, so that the depth counts along the third, off the rail.
    fn axes(&self) -> ([f64; 3], [f64; 3]) {
        let mut x = [0.0; 3];
        if let Some(v) = x.get_mut(self.across) {
            *v = 1.0;
        }
        // The first across the way off the rail, which lies along y.
        ([-x[2] * self.out, 0.0, x[0] * self.out], x)
    }

    /// The point `along` it, at the place `y` in depth and `across` it.
    fn point(&self, along: f64, y: f64, across: f64) -> [f64; 3] {
        if self.along == 0 { [along, y, across] } else { [across, y, along] }
    }
}

/// A face picked in the form.
struct Pick {
    body: String,
    face: Option<u64>,
    /// Where it was clicked, in the design.
    point: Option<[f64; 3]>,
}

/// What is picked in the field `field`.
fn picks(params: &Value, field: &str) -> Vec<Pick> {
    let point = |v: &Value| Some([v[0].as_f64()?, v[1].as_f64()?, v[2].as_f64()?]);
    let of =
        |v: &Value| Some(Pick { body: v["body"].as_str().or(v["name"].as_str())?.to_string(), face: v["index"].as_u64(), point: point(&v["point"]) });
    params[field].as_array().into_iter().flatten().filter_map(of).collect()
}

fn rail_with<'a>(l: &'a Links, body: &str) -> Option<&'a Rail> {
    l.rails.iter().find(|r| r.run.bodies.iter().any(|b| b == body))
}

/// The device the body called `body` is of.
fn device_with<'a>(host: &mut dyn Host, l: &Links, design: &'a Design, body: &str) -> Result<Device<'a>, Error> {
    let seat = |why: String| Error::invalid("seat", why);
    let found = design.bodies.iter().find(|b| b.counted.name == body).ok_or_else(|| seat(format!("there is no body `{body}` in the design")))?;
    if let Some(i) = found.owner {
        let of = design.built.get(i).filter(|c| c.role == Role::Device).ok_or_else(|| {
            let of = design.built.get(i).map_or("cabinet", |c| c.role.name());
            seat(format!("`{}` is of the {}, not of a device: pick a face of the device", found.block.name, of.to_lowercase()))
        })?;
        return Ok(device_at(l, design, i, of));
    }
    let (path, component, name) = found.top.clone().ok_or_else(|| {
        seat(format!(
            "`{}` is in no component of its own, so it cannot slide: right-click it, make a component of it, and pick again",
            found.block.name
        ))
    })?;
    let bodies: Vec<&Placed> = design.bodies.iter().filter(|b| b.owner.is_none() && b.path.starts_with(&path)).collect();
    let meta = host.run("component.metadata", &json!({"component": component}))?;
    let part_number = meta["part_number"].as_str().map(str::trim).filter(|s| !s.is_empty()).map(str::to_string);
    let block = Block::around(&name, bodies.iter().map(|b| &b.block)).unwrap_or_else(|| found.block.clone());
    Ok(Device { name, path, part_number, id: None, side: None, bodies, block })
}

/// The device that the component `at` of the panel is.
fn device_at<'a>(l: &Links, design: &'a Design, at: usize, c: &design::Built) -> Device<'a> {
    let bodies: Vec<&Placed> = design.bodies.iter().filter(|b| b.owner == Some(at)).collect();
    let known = l.part_number_of(c.device.as_deref()).map(str::to_string);
    Device {
        name: l.name_of(c.device.as_deref()).unwrap_or(&c.name).to_string(),
        path: c.path.clone(),
        id: c.device.clone(),
        side: Some(c.location.side),
        part_number: known.or_else(|| c.manufacturer_part_no.as_deref().map(str::trim).map(str::to_string)),
        block: Block::around(&c.name, bodies.iter().map(|b| &b.block)).unwrap_or(Block { name: c.name.clone(), min: [0.0; 3], max: [0.0; 3] }),
        bodies,
    }
}

/// The bodies a preview measures: those of the rails, and of the plate and the door they are counted from where one has rails; and those of the device
/// that `seat` or else the row clicked last says.
fn needed(l: &Links, built: &[Built], places: &[Place], seat: Option<&Pick>, row: Option<&str>) -> Vec<String> {
    let role = |p: &Place| p.owner.and_then(|i| built.get(i)).map(|c| c.role);
    let picked = seat.and_then(|p| places.iter().find(|q| q.full == p.body));
    let is_device = picked.is_some_and(|p| matches!(role(p), None | Some(Role::Device)));
    let clicked = row.filter(|_| !is_device).and_then(|r| links::named_by(l, r).ok());
    let has_rails = |is_there: fn(Side) -> bool| built.iter().any(|c| c.role == Role::Rails && is_there(c.location.side));
    let (on_plate, on_door) = (has_rails(|s| s == Side::Plate), has_rails(Side::is_door));
    let is_needed = |p: &&Place| {
        let of = p.owner.and_then(|i| built.get(i));
        let is_clicked =
            matches!((&clicked, of), (Some(Subject::Wanted(w)), Some(c)) if c.role == Role::Device && c.device.as_deref() == Some(&w.id));
        let is_picked = picked.is_some_and(|q| q.full == p.full || q.owner == p.owner && q.top == p.top && (q.owner.is_some() || q.top.is_some()));
        let is_of_rails = match role(p) {
            Some(Role::Rails) => true,
            Some(Role::Plate) => on_plate,
            Some(Role::Door) => on_door,
            _ => false,
        };
        is_clicked || is_picked || is_of_rails
    };
    places.iter().filter(is_needed).map(|p| p.full.clone()).collect()
}

/// The device of the row clicked last.
fn device_clicked<'a>(l: &Links, design: &'a Design, row: Option<&Subject>) -> Result<Device<'a>, Error> {
    let Some(Subject::Wanted(w)) = row.filter(|s| matches!(s, Subject::Wanted(w) if w.role == Role::Device)) else {
        return Err(Error::invalid("seat", "pick the face of the device that sits against the rail, or click the device in the list first"));
    };
    let is_it = |c: &design::Built| c.role == Role::Device && c.device.as_deref() == Some(&w.id) && !c.bodies.is_empty();
    let found: Vec<(usize, &design::Built)> = design.built.iter().enumerate().filter(|(_, c)| is_it(c)).collect();
    match found.as_slice() {
        [(i, c)] => Ok(device_at(l, design, *i, c)),
        [] => Err(Error::invalid("seat", format!("{} has no part in 3D: assign it first, or pick a face of the device", w.name()))),
        more => Err(Error::invalid("seat", format!("{} is in 3D {} times: pick a face of the one that is meant", w.name(), more.len()))),
    }
}

/// Whether `rail` lies across the front, as those on the mounting plate and on the door do.
fn is_level_with_front(rail: &Rail) -> bool {
    rail.run.side == Side::Plate || rail.is_on_door()
}

/// The rail across the front that `d` stands at now: of several the nearest.
fn rail_at<'a>(l: &'a Links, d: &Device) -> Option<&'a Rail> {
    let of = |r: &'a Rail| Some((r, r.run.carries(&r.run.side.flat_box(&d.block))?));
    l.rails.iter().filter(|r| is_level_with_front(r)).filter_map(of).min_by(|a, b| a.1.total_cmp(&b.1)).map(|(r, _)| r)
}

/// How `d` sits on `track`, from what is picked and what is remembered: the seat and the height of its middle now, all to remember, and whether
/// it was remembered.
fn how_it_sits(host: &mut dyn Host, params: &Value, d: &Device, track: &Track, seat: Option<&Pick>) -> Result<(Flat, f64, Seat, bool), Error> {
    let known = match &d.part_number {
        Some(p) => seats::of(host, p)?,
        None => None,
    };
    let look = |host: &mut dyn Host, p: &Pick| match p.face {
        Some(n) => seats::picked(host, &d.bodies, &d.block, &p.body, n),
        None => Ok(None),
    };
    let asked = match seat {
        Some(p) => look(host, p)?,
        None => None,
    };
    // It looks at the rail, against the way out of it.
    let new = asked.filter(|(f, _)| f.looks[1] * track.out < -0.999);
    let of = d.part_number.as_deref().map_or(String::new(), |p| format!(" ({p})"));
    let (seat, mut how, is_known) = match (new, known) {
        (Some((flat, seated)), _) => (flat, Seat { seat: seated, top: None, bottom: None, height: 0.0, depth: 0.0 }, false),
        (None, Some(known)) => {
            let flat = known.seat.find(host, &d.bodies, &d.block)?.filter(|f| f.looks[1] * track.out < -0.999);
            let flat = flat.ok_or_else(|| not_as_remembered(d))?;
            (flat, known, true)
        }
        (None, None) => {
            let words = if seat.is_some() { "the face picked is not flat or does not look at the rail" } else { "it was not put on a rail before" };
            return Err(Error::invalid(
                "seat",
                format!(
                    "{}{of}: {words}. Pick the face of it that sits against the rail. When that is hidden, hold the left button still on the device and choose it from the list",
                    d.name
                ),
            ));
        }
    };
    let [top, bottom] = ["top", "bottom"].map(|field| picks(params, field));
    if !top.is_empty() || !bottom.is_empty() {
        (how.top, how.bottom) = (None, None);
    }
    // The place of the face at each edge.
    let mut at = [None; 2];
    let fields = [("top", "Top", "Bottom", &top, &mut how.top, -1.0), ("bottom", "Bottom", "Top", &bottom, &mut how.bottom, 1.0)];
    for ((at, (edge, way)), (field, title, other, picked, kept, looks)) in at.iter_mut().zip(track.edges()).zip(fields) {
        let is_right = |f: &Flat| f.looks[track.across] * looks > 0.999;
        if let Some(p) = picked.first() {
            let found = look(host, p)?.filter(|(f, _)| is_right(f));
            let (flat, seated) = found.ok_or_else(|| {
                Error::invalid(
                    field,
                    format!(
                        "the face picked for {title} has to be a flat one of {} that looks {way} and rests on the {edge} of the rail. This one slopes, looks another \
                         way or is of something else: pick another, or leave {title} empty and pick {other}",
                        d.name
                    ),
                )
            })?;
            *kept = Some(seated);
            *at = Some(flat.middle[track.across]);
        } else if let Some(seated) = kept {
            let flat = seated.find(host, &d.bodies, &d.block)?.filter(is_right).ok_or_else(|| not_as_remembered(d))?;
            *at = Some(flat.middle[track.across]);
        }
    }
    let half = track.block.size()[track.across] / 2.0;
    let level = match at {
        [Some(top), Some(bottom)] => (top + bottom) / 2.0,
        [Some(top), None] => top - half,
        [None, Some(bottom)] => bottom + half,
        [None, None] => d.block.centre()[track.across],
    };
    how.height = params["height"].as_f64().unwrap_or(how.height);
    how.depth = params["depth"].as_f64().unwrap_or(how.depth);
    Ok((seat, level, how, is_known))
}

fn not_as_remembered(d: &Device) -> Error {
    let of = d.part_number.as_deref().unwrap_or_default();
    Error::invalid(
        "seat",
        format!(
            "the faces remembered for {of} are not on {} as they were: it is another model, or stands turned. Pick its Seat again, and its Top or Bottom",
            d.name
        ),
    )
}

/// The joints of `listed` that earlier runs made for the device at `occurrence`.
///
/// # Errors
/// `unsupported` for any other joint on it.
fn own_joints<'a>(l: &Links, d: &Device, occurrence: &Value, listed: &'a Value) -> Result<Vec<&'a Value>, Error> {
    let mut own = Vec::new();
    for j in listed["joints"].as_array().into_iter().flatten().filter(|j| j["suppressed"] != true) {
        if j["a"] != *occurrence && j["b"] != *occurrence {
            continue;
        }
        let name = j["name"].as_str().unwrap_or_default();
        let is_ours =
            j["type"] == "slider" && j["b"] == *occurrence && name.contains(ON) && l.rails.iter().any(|r| r.run.holder.last() == Some(&j["a"]));
        if !is_ours {
            return Err(Error::Unsupported(format!(
                "{} is held by the joint `{name}`, which was not made with Put on rail: delete that joint in SolidCraft, then press Put on rail again",
                d.name
            )));
        }
        own.push(&j["id"]);
    }
    Ok(own)
}

/// Fail when `reply` names a conflict or an error.
fn check(command: &str, reply: &Value) -> Result<(), Error> {
    let all: Vec<&Value> = ["conflicts", "errors"].iter().flat_map(|k| reply[*k].as_array().into_iter().flatten()).collect();
    if all.is_empty() {
        return Ok(());
    }
    let words = |v: &Value| v["message"].as_str().or(v.as_str()).map_or_else(|| v.to_string(), str::to_string);
    Err(Error::command(command, format!("{}. Nothing was changed", all.into_iter().map(words).collect::<Vec<_>>().join("; "))))
}

/// `v` to a tenth, as a person reads it.
fn tenth(v: f64) -> f64 {
    (v.abs() * 10.0).round() / 10.0
}

/// What the form shows while it holds `values`: the offsets the device has on the rail it is on now, or nothing.
///
/// # Errors
/// Whatever SolidCraft refuses.
pub(crate) fn present(host: &mut dyn Host, values: &Value) -> Result<Value, Error> {
    let sliders = host.run("joint.list", &json!({"kinds": ["slider"], "quiet": true}))?;
    let is_ours = |j: &&Value| j["suppressed"] != true && j["name"].as_str().is_some_and(|n| n.contains(ON));
    let ours: Vec<&Value> = sliders["joints"].as_array().into_iter().flatten().filter(is_ours).collect();
    if ours.is_empty() {
        return Ok(json!({}));
    }
    // The placements the face picked lies in.
    let mut within: Vec<Value> = Vec::new();
    let seat = picks(values, "seat");
    if let Some(p) = seat.first() {
        let listed = host.run("component.list", &json!({"compact": true, "bodies": true}))?;
        let all = listed["components"].as_array().map(Vec::as_slice).unwrap_or_default();
        let mut holder = all.iter().find(|c| c["bodies"].as_array().is_some_and(|b| b.iter().any(|b| *b == p.body)));
        while let Some(o) = holder.map(|c| &c["occurrences"][0]).filter(|o| o["id"].is_i64() && !within.contains(&o["id"])) {
            within.push(o["id"].clone());
            holder = all.iter().find(|c| c["id"] == o["parent"]);
        }
    }
    let is_rail = ours.iter().any(|j| within.contains(&j["a"]));
    let joint = if seat.is_empty() || is_rail {
        let Some(row) = pick::kept(host)?.located else { return Ok(json!({})) };
        ours.iter().find(|j| j["name"].as_str().and_then(|n| n.strip_prefix(row.name.as_str())).is_some_and(|rest| rest.starts_with(ON)))
    } else {
        ours.iter().find(|j| within.contains(&j["b"]))
    };
    let of = |k: usize| joint.and_then(|j| j["offset_xy"][k].as_f64()).map(|v| json!({"default": (v * 1e3).round() / 1e3 + 0.0}));
    Ok(match (of(0), of(1)) {
        (Some(height), Some(depth)) => json!({"height": height, "depth": depth}),
        _ => json!({}),
    })
}

/// The values the form opens again with: those of `params`, with the picks on `d` moved by `moved`, in the design, with it, as SolidCraft takes no pick that is off
/// its face.
fn once_more(params: &Value, d: &Device, how: &Seat, moved: [f64; 3]) -> Value {
    let mut again = params.clone();
    for field in FACES {
        for p in again.get_mut(field).and_then(Value::as_array_mut).into_iter().flatten() {
            if !d.bodies.iter().any(|b| p["body"] == b.counted.name) {
                continue;
            }
            for (v, by) in p.get_mut("point").and_then(Value::as_array_mut).into_iter().flatten().zip(moved) {
                *v = json!(v.as_f64().unwrap_or(0.0) + by);
            }
        }
    }
    (again["height"], again["depth"]) = (json!(how.height), json!(how.depth));
    again
}

/// `put-on-rail`: seat a device on a rail, or show how it would sit.
///
/// # Errors
/// `invalid-input` for a pick that does not fit, in words that say what to pick; `unsupported` for a device another joint holds, one that is grounded or longer
/// than the rail; whatever a command refuses.
pub(crate) fn put_on_rail(host: &mut dyn Host, params: &Value) -> Result<Value, Error> {
    let is_preview = host.run("plugin.preview", &json!({}))?["preview"] == true;
    let (seat, rail) = (picks(params, "seat"), picks(params, "rail"));
    let row = pick::kept(host)?.pick.map(|p| p.row);
    let choose = |l: &Links, built: &[Built], places: &[Place]| needed(l, built, places, seat.first(), row.as_deref());
    let (l, design) = links::links_within(host, if is_preview { Some(&choose) } else { None })?;
    let Some(design) = design.filter(|_| !l.rails.is_empty()) else {
        return Err(Error::Unsupported(
            "no rail is assigned: select the component that holds the rails, click Rails in Devices and press Assign/Unassign".into(),
        ));
    };
    let (mut seat, mut rail) = (seat.first(), rail.first());
    if rail.is_none() && seat.is_some_and(|p| rail_with(&l, &p.body).is_some()) {
        (seat, rail) = (None, seat);
    }
    let row = row.and_then(|r| links::named_by(&l, &r).ok());
    let d = match seat {
        Some(p) => device_with(host, &l, &design, &p.body)?,
        None => device_clicked(&l, &design, row.as_ref())?,
    };
    let stands = rail_at(&l, &d);
    let to = match (rail, stands, &row) {
        (Some(p), ..) => rail_with(&l, &p.body).ok_or_else(|| Error::invalid("rail", format!("`{}` is no rail: pick any face of a rail", p.body)))?,
        (None, Some(r), _) => r,
        (None, None, Some(Subject::Rail(r))) => r,
        _ => return Err(Error::invalid("rail", format!("{} stands at no rail: pick any face of the rail it goes to", d.name))),
    };
    let occurrence = d.path.last().cloned().unwrap_or_default();
    if occurrence.as_i64().is_some_and(|o| design.grounded.contains(&o)) {
        return Err(Error::Unsupported(format!(
            "{} is grounded, so it cannot move: right-click it in the Browser, Unground, and press Put on rail again",
            d.name
        )));
    }

    if !is_level_with_front(to) {
        return Err(Error::invalid(
            "rail",
            format!("{} is {}: a device is put on a rail of the mounting plate or the door only", to.name, location::on(to.run.side)),
        ));
    }
    let door = Sheets::of(&design.built).door;
    let track = Track::of(to, door.block());
    let (face, level, how, is_known) = how_it_sits(host, params, &d, &track, seat)?;
    let (from, size) = (track.block.min[track.along], d.block.size()[track.along]);
    let length = track.block.size()[track.along];
    if size > length {
        return Err(Error::Unsupported(format!("{} is {} mm wide and {} is {} mm long", d.name, tenth(size), to.name, tenth(length))));
    }
    let limits = [size / 2.0, length - size / 2.0];
    let now = d.block.centre()[track.along] - from;
    // What a person picked is a place in the design.
    let asked = rail.and_then(|p| p.point).map_or(now, |p| host.frame().to_cabinet(p)[track.along] - from);
    let value = asked.clamp(limits[0], limits[1]);
    let [up, back] = track.off(&face, level, &how);
    if let Some(r) = stands.filter(|r| r.run.horizontal == to.run.horizontal && r.run.side == to.run.side) {
        // An offset the person gave is no sign of a wrong face.
        let [high, deep] = Track::of(r, door.block()).off(&face, level, &how);
        let is_far = |off: f64, given: f64| off.abs() > MOST_MM && (off - given).abs() > MOST_MM;
        let (is_high, is_deep) = (is_far(high, how.height), is_far(deep, track.out * how.depth));
        if is_high || is_deep {
            let [(first, _), (second, _)] = track.edges();
            let (by, way, field, which) = if is_deep {
                (deep, "in depth", "seat", "A wrong face, most likely: Seat is the face that lies against the front of the rail".to_string())
            } else if how.top.is_none() && how.bottom.is_none() {
                (high, "in height", "top", format!("Pick its Top, the face that rests on the {first} of the rail, or its Bottom, on the {second}"))
            } else {
                let field = if how.top.is_some() { "top" } else { "bottom" };
                (high, "in height", field, format!("A wrong face, most likely: Top rests on the {first} of the rail, and Bottom on the {second}"))
            };
            return Err(Error::invalid(
                field,
                format!("{} would move {} mm {way} to sit on {}. {which}. Nothing was changed", d.name, tenth(by), to.name),
            ));
        }
    }

    let holder = to.run.holder.last().cloned().unwrap_or_default();
    let listed = host.run("joint.list", &json!({"occurrences": [occurrence, holder]}))?;
    let own = own_joints(&l, &d, &occurrence, &listed)?;
    let moved = track.point(value - now, back, up);
    if is_preview {
        host.run("occurrence.move", &json!({"occurrence": occurrence, "path": d.path, "space": "world", "translate": moved, "capture": false}))?;
        return Ok(json!({"device": d.name, "rail": to.name, "changed": true}));
    }
    for joint in own {
        host.run("joint.delete", &json!({"joint": joint}))?;
    }
    let can_move = listed["dof"].as_array().into_iter().flatten().any(|f| f["occurrence"] == holder && f["dof"].as_f64().is_some_and(|n| n > 0.0));
    let is_grounded_now = to.run.side == Side::Plate && can_move;
    if is_grounded_now {
        check("occurrence.ground", &host.run("occurrence.ground", &json!({"occurrence": holder, "grounded": true}))?)?;
    }
    // The joint counts from the end of the rail that its z looks away from.
    let (z, x) = track.axes();
    let is_ahead = z[track.along] > 0.0;
    let (end, slid) = if is_ahead { (from, value) } else { (from + length, length - value) };
    let name = format!("{} on {}", d.name, to.name);
    let made = host.run(
        "joint.create",
        &json!({
            "type": "slider", "name": name, "quiet": true,
            "a": {"occurrence": holder, "point": track.point(end, track.front, track.block.centre()[track.across]), "z": z, "x": x},
            "b": {"occurrence": occurrence, "point": track.point(now + from, face.middle[1], level), "z": z, "x": x},
            "flip": true, "offset_x": how.height, "offset_y": how.depth,
            "values": [slid], "limits": [limits],
        }),
    )?;
    check("joint.create", &made)?;

    let world = design::measure(host, None)?;
    let along_with = check_moved(&design, &d, &world, moved)?;
    let stood = Block::around(&d.name, d.bodies.iter().filter_map(|b| world.get(&b.counted.name)).map(|m| &m.block));
    if let (Some(id), Some(block)) = (&d.id, &stood) {
        tags::follow(host, id, block)?;
    }
    if let Some(p) = &d.part_number {
        seats::remember(host, p, &how)?;
    }
    if params["keep_open"] == true {
        // With no window there is no form and SolidCraft ends the run here, in words of its own to which it adds this.
        host.note("`keep_open` opens the form again for a person at the window: leave it out");
        host.open_form("put-on-rail", &once_more(params, &d, &how, host.frame().to_design(moved)))?;
    }

    let mut words = format!("{name}: {}.", told(moved, track.out));
    if !along_with.is_empty() {
        words.push_str(&format!(" With it moved {}.", along_with.join(", ")));
    }
    for (other, by) in overlaps(&l, &design, &d, &world, &track) {
        words.push_str(&format!(" It overlaps {other} by {} mm: slide one of them along the rail.", tenth(by)));
    }
    if let Some(side) = d.side.filter(|s| *s != to.run.side) {
        words.push_str(&format!(
            " It is located {} and the rail {}: press Location to have it exported there.",
            location::on(side),
            location::on(to.run.side)
        ));
    }
    if is_grounded_now {
        words.push_str(
            " The rails are grounded now, so that a device slides and they stay. To move them, right-click them in the Browser and choose Unground.",
        );
    }
    match &d.part_number {
        Some(p) if is_known => words.push_str(&format!(" It sits as remembered for {p}{}.", offsets(&how))),
        Some(p) => words.push_str(&format!(" Remembered for {p}: for the next one, any face of it will do as Seat.")),
        None => words.push_str(" It has no part number, so its faces are not remembered."),
    }
    crate::say(host, &words)?;
    Ok(json!({
        "device": d.name, "rail": to.name, "joint": made["joint"], "moved": moved.map(|v| (v * 1e3).round() / 1e3), "changed": true,
        "message": words,
    }))
}

/// The offsets a device sits with, in brackets, or nothing.
fn offsets(how: &Seat) -> String {
    let of = |v: f64, word: &str| (v != 0.0).then(|| format!("{word} offset {v}"));
    let all: Vec<String> = [of(how.height, "height"), of(how.depth, "depth")].into_iter().flatten().collect();
    if all.is_empty() { String::new() } else { format!(" ({})", all.join(", ")) }
}

/// The move `by` in words, `out` being the way off the rail.
fn told(by: [f64; 3], out: f64) -> String {
    let way = |v: f64, plus: &str, minus: &str| (v.abs() >= TOLD_MM).then(|| format!("{} {}", tenth(v), if v > 0.0 { plus } else { minus }));
    let (plus, minus) = if out < 0.0 { ("back", "forward") } else { ("off the door", "towards the door") };
    let all: Vec<String> =
        [way(by[0], "to the right", "to the left"), way(by[1], plus, minus), way(by[2], "up", "down")].into_iter().flatten().collect();
    if all.is_empty() { "it stood right already".into() } else { all.join(", ") }
}

/// See that `d` moved by `by` and nothing of the cabinet did. The names of other parts that moved with it.
fn check_moved(design: &Design, d: &Device, world: &World, by: [f64; 3]) -> Result<Vec<String>, Error> {
    let mut others: Vec<String> = Vec::new();
    for b in &design.bodies {
        let Some(after) = world.get(&b.counted.name) else { continue };
        let is_own = d.bodies.iter().any(|o| o.counted.name == b.counted.name);
        let to = if is_own { by } else { [0.0; 3] };
        let is_there = (0..3).all(|k| (after.block.centre()[k] - b.block.centre()[k] - to[k]).abs() <= EXACT_MM);
        if is_there {
            continue;
        }
        let owner = b.owner.and_then(|i| design.built.get(i));
        if is_own || owner.is_some_and(|c| c.role != Role::Device) {
            return Err(Error::Unsupported(format!(
                "SolidCraft would not put {} there alone, but move `{}` too: see which joints or rigid groups hold them. Nothing was changed",
                d.name, b.block.name
            )));
        }
        let name = owner.map(|c| c.name.clone()).or_else(|| b.top.as_ref().map(|(_, _, n)| n.clone())).unwrap_or_else(|| b.block.name.clone());
        if !others.contains(&name) {
            others.push(name);
        }
    }
    Ok(others)
}

/// The other parts that `d` overlaps now, and by how much along the rail.
fn overlaps(l: &Links, design: &Design, d: &Device, world: &World, track: &Track) -> Vec<(String, f64)> {
    let mut parts: Vec<(&[Value], String, Vec<&Block>)> = Vec::new();
    for b in &design.bodies {
        let Some(after) = world.get(&b.counted.name) else { continue };
        let of = match b.owner.and_then(|i| design.built.get(i)) {
            Some(c) if c.role == Role::Device => (c.path.as_slice(), l.name_of(c.device.as_deref()).unwrap_or(&c.name).to_string()),
            Some(_) => continue,
            None => b.top.as_ref().map_or((b.path.as_slice(), b.block.name.clone()), |(path, _, name)| (path.as_slice(), name.clone())),
        };
        match parts.iter_mut().find(|(path, name, _)| *path == of.0 && *name == of.1) {
            Some((_, _, blocks)) => blocks.push(&after.block),
            None => parts.push((of.0, of.1, vec![&after.block])),
        }
    }
    let around = |blocks: &[&Block]| Block::around("part", blocks.iter().copied());
    let Some(own) = parts.iter().find(|(path, ..)| *path == d.path.as_slice()).and_then(|(_, _, b)| around(b)) else { return Vec::new() };
    let mut found = Vec::new();
    for (_, name, blocks) in parts.iter().filter(|(path, ..)| *path != d.path.as_slice()) {
        let Some(other) = around(blocks) else { continue };
        let by = [0, 1, 2].map(|k| own.max[k].min(other.max[k]) - own.min[k].max(other.min[k]));
        if by.iter().all(|v| *v > OVERLAP_MM) {
            found.push((name.clone(), by[track.along]));
        }
    }
    found
}
