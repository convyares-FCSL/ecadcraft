//! The entry `goto`: keep the row clicked for the ribbon, and show its part.
//!
//! # Semantics
//! - A click on a row while a part is selected in 3D that is nothing of the panel, or is one of several the row has, is the click before
//!   Assign/Unassign: the part stays selected. A double-click always goes.
//! - A part that an earlier click on a row selected, and that was unassigned since, is no part the person chose for this row: a row with a
//!   part of its own goes to that, so that the next press does not put the one on the other.
//! - An agent names a `device` instead, which is kept as a row clicked is, and its group is opened.
//! - A click on a group's row opens or closes it, and one on the first row does nothing. Neither is a pick for the buttons, which then have none, and neither changes anything in 3D.
//! - A click on an empty row does nothing at all: the row picked before stays the buttons'.
//! - The part is selected and seen from the front. For one inside the cabinet the door, what is assigned on it and the enclosure are
//!   hidden, and for one on the door they are shown again. SolidCraft has no way for a plugin to look past a part without that, and
//!   each change of what is hidden is an undo step; a click that changes nothing of it adds none.
//! - The rows **Rails** and **Trunking** go to all the components they have. Free parts that are selected, one or several, stay selected for
//!   Assign/Unassign.
//! - A rail is gone to as a part of its face is, with its own bodies selected and all of it in view, with the devices on it.
//! - What holds the part is never hidden. The tags in 3D (`tags`) follow what is hidden, in the same step.
//!
//! Excludes: which part it is (`links`) and which face a device is on (`standing`).

use std::collections::BTreeSet;

use serde_json::{Value, json};

use crate::block::Block;
use crate::design::{self, Built};
use crate::exchange::Face;
use crate::links::{self, Links, Selected, Subject};
use crate::list::Click;
use crate::pick::{self, Pick};
use crate::role::Role;
use crate::standing::{self, Sheet};
use crate::{Error, Host, export, list, tags, waiting};

/// How much more than the part the view takes in, so that one sees where it is.
const ROOM: f64 = 3.0;
/// The same for a rail, of which one wants to see all and no more.
const RAIL_ROOM: f64 = 1.3;
/// SolidCraft shows, of a view with no perspective, 0.4 of the camera's distance above and below its middle.
const HALF_HEIGHT: f64 = 0.4;
/// The least half height of a view, in millimetres.
const LEAST_MM: f64 = 20.0;

/// `goto`: keep the row and go to its part.
///
/// # Errors
/// `invalid-input` when no row is named; whatever a command refuses.
pub(crate) fn goto(host: &mut dyn Host, params: &Value) -> Result<Value, Error> {
    let word = |key: &str| params[key].as_str().map(str::trim).filter(|s| !s.is_empty());
    let named = word("device").or(word("row")).ok_or_else(|| Error::invalid("device", "name the device to go to: its tag or its id"))?;
    if let Some(click) = list::click(named) {
        if matches!(click, Click::Empty) {
            return Ok(json!({}));
        }
        return group(host, &click, params["event"] == "edit");
    }
    // Kept first: after a click on a row that is gone, a button must not take the row before it.
    pick::keep(host, Pick { row: named.to_string(), done: BTreeSet::new() })?;
    if waiting::file_of(named).is_some() {
        return Ok(json!({"said": "Press Import/Refresh to bring the devices of that panel into this design."}));
    }
    let l = links::links(host)?;
    let subject = links::named_by(&l, named)?;
    let group = subject.group();
    pick::change(host, |k| {
        k.open.insert(group);
    })?;
    let (name, about) = (subject.name(), subject.about(&l));
    let parts = subject.parts(&l);
    let say = |words: String| format!("{about} {words}").trim().to_string();
    let used = pick::kept(host)?.used;
    if let Subject::Rail(rail) = &subject {
        let items: Vec<Value> = rail.run.bodies.iter().map(|b| json!({"type": "body", "name": b})).collect();
        host.run("drawing.close", &json!({}))?;
        host.run("select.set", &json!({"items": items}))?;
        let (seen, next) = look(host, &l, &subject, &[])?;
        links::fill(host, &l, next.or_else(|| Some(format!("{name} selected"))))?;
        return Ok(json!({"selected": rail.run.bodies, "said": say(seen)}));
    }
    if let Subject::Runs(role) = &subject
        && let Ok(chosen) = links::selected_all(host, &l)?
        && !chosen.is_empty()
        && chosen.iter().all(|(p, _)| l.is_free(p))
        && (parts.is_empty() || params["event"] == "select" && !chosen.iter().any(|(p, _)| used.contains(&p.id)))
    {
        let words = say(format!("{} selected: press Assign/Unassign to have {} as {name}.", links::are(&chosen), links::it(chosen.len())));
        links::fill(host, &l, Some(format!("Ready for {}", role.word())))?;
        return Ok(json!({"selected": [], "said": words}));
    }
    if (params["event"] == "select" || parts.is_empty())
        && matches!(subject, Subject::Wanted(_))
        && let Selected::One(p, _) = links::selected(host, &l)?
        && (l.is_free(p) && (parts.is_empty() || !used.contains(&p.id)) || parts.len() > 1 && parts.iter().any(|q| q.id == p.id))
    {
        let or = if parts.is_empty() { String::new() } else { format!(", or double-click {name} to go to the part it has") };
        let words = say(format!("`{}` is selected: press Assign/Unassign to make it {name}{or}.", p.name));
        links::fill(host, &l, Some("Ready to assign".into()))?;
        return Ok(json!({"selected": [], "said": words}));
    }
    if parts.is_empty() {
        let (how, status) = match subject {
            Subject::Runs(_) => {
                (format!("Select each component that holds {}, click {name} and press Assign/Unassign.", name.to_lowercase()), "Select the parts")
            }
            _ => (format!("{name} has no part yet. Select the part in 3D, click {name} and press Assign/Unassign."), "Select its part"),
        };
        let words = say(how);
        links::fill(host, &l, Some(status.into()))?;
        return Ok(json!({"selected": [], "said": words}));
    }
    let paths: Vec<Vec<i64>> = parts.iter().flat_map(|p| l.placements(p)).collect();
    let items: Vec<Value> = paths.iter().map(|path| json!({"type": "occurrence", "path": path})).collect();
    // A sheet that is open lies over the design.
    host.run("drawing.close", &json!({}))?;
    host.run("select.set", &json!({"items": items}))?;
    pick::change(host, |k| k.used = parts.iter().map(|p| p.id).collect())?;
    let (seen, next) = look(host, &l, &subject, &paths)?;
    let trouble = subject.trouble(&l);
    let words = say([seen, trouble.as_ref().map(|t| t.words.clone()).unwrap_or_default()].join(" "));
    links::fill(host, &l, trouble.map(|t| t.brief).or(next).or_else(|| Some(format!("{name} selected"))))?;
    Ok(json!({"selected": parts.iter().map(|p| p.id).collect::<Vec<_>>(), "said": words}))
}

/// Open or close the group clicked, if it is one. The second click of a double-click comes as an event of its own, `is_second`, and does nothing.
fn group(host: &mut dyn Host, click: &Click, is_second: bool) -> Result<Value, Error> {
    if is_second {
        return Ok(json!({}));
    }
    pick::change(host, |k| {
        k.pick = None;
        match click {
            Click::Total | Click::Empty => {}
            Click::Open(name) => drop(k.open.insert((*name).to_string())),
            Click::Close(name) => drop(k.open.remove(*name)),
        }
    })?;
    let l = links::links(host)?;
    links::fill(host, &l, None)?;
    Ok(json!({}))
}

/// Show or hide the placements `paths`.
fn set_visible(host: &mut dyn Host, visible: bool, paths: &[&Vec<Value>]) -> Result<(), Error> {
    if paths.is_empty() { Ok(()) } else { host.run("browser.visibility", &json!({"visible": visible, "paths": paths})).map(|_| ()) }
}

/// Look at the placements `paths` of `subject` from the front, with nothing of the cabinet before them. What to say of it, and in the panel.
fn look(host: &mut dyn Host, l: &Links, subject: &Subject, paths: &[Vec<i64>]) -> Result<(String, Option<String>), Error> {
    let design = design::read(host, &l.enclosure)?;
    let mut paths: Vec<Vec<Value>> = paths.iter().map(|p| p.iter().map(|o| json!(o)).collect()).collect();
    let rail = if let Subject::Rail(r) = subject { Some(*r) } else { None };
    paths.extend(rail.map(|r| r.run.assigned.clone()));
    let is_asked = |c: &&Built| paths.contains(&c.path);
    let (plate, door) = export::sheets(&design.built);
    let is_before = |c: &&Built| match c.role {
        Role::Door | Role::Enclosure => true,
        Role::Device | Role::Rails | Role::Trunking => c.block().is_some_and(|b| standing::is_on_door(&b, &plate, &door)),
        Role::Plate => false,
    };
    let before: Vec<&Built> = design.built.iter().filter(is_before).collect();
    let is_outside = before.iter().any(is_asked) || matches!(door, Sheet::Unknown(_));
    // Hiding a component hides all that is in it.
    let holds = |c: &Built| paths.iter().any(|p| p.starts_with(&c.path));
    let hidden: Vec<&Built> = if is_outside { Vec::new() } else { before.iter().filter(|c| !holds(c)).copied().collect() };
    let shown: Vec<&Vec<Value>> = paths.iter().chain(before.iter().filter(|_| is_outside).map(|c| &c.path)).collect();
    set_visible(host, true, &shown)?;
    set_visible(host, false, &hidden.iter().map(|c| &c.path).collect::<Vec<_>>())?;
    tags::follow(host, &design)?;
    let mut on_it: Vec<String> = Vec::new();
    let blocks: Vec<Block> = match rail {
        None => design.built.iter().filter(is_asked).filter_map(Built::block).collect(),
        Some(r) => {
            let face = if r.is_on_door() { Face::Door } else { Face::Plate };
            let stands = |c: &&Built| {
                let on = |b: &Block| standing::faces_of(b, &plate, &door).contains(&face) && r.run.carries(&r.run.side.flat_box(b)).is_some();
                c.role == Role::Device && c.block().is_some_and(|b| on(&b))
            };
            let on: Vec<&Built> = design.built.iter().filter(stands).collect();
            on_it = on.iter().map(|c| l.name_of(c.device.as_deref()).unwrap_or(&c.name).to_string()).collect();
            on_it.sort_by(|a, b| links::in_order(a, b));
            on.iter().filter_map(|c| c.block()).chain([r.run.block.clone()]).collect()
        }
    };
    let around = Block::around("part", blocks.iter());
    let Some(around) = around else { return Ok((format!("{} has no body yet, so there is nothing to see.", subject.name()), None)) };
    let ([w, _, h], [x, _, z]) = (around.size(), around.centre());
    let room = if rail.is_some() { RAIL_ROOM } else { ROOM };
    let half = (w.hypot(h) / 2.0 * room).max(LEAST_MM);
    let camera = json!({"target": [x, around.min[1], z], "yaw": 0.0, "pitch": 0.0, "distance": half / HALF_HEIGHT, "fov": 0.0});
    host.run("view.apply", &json!({"camera": camera}))?;
    let on_it = match (rail, on_it.as_slice()) {
        (None, _) => String::new(),
        (Some(_), []) => "No device is on it. ".into(),
        (Some(_), of) => format!("On it: {}. ", of.join(", ")),
    };
    if hidden.is_empty() {
        return Ok((on_it.trim_end().into(), None));
    }
    let has = |role: Role| hidden.iter().any(|c| c.role == role);
    let mut names: Vec<&str> = Vec::new();
    names.extend(has(Role::Door).then_some("the door"));
    names.extend(hidden.iter().any(|c| c.role == Role::Device).then_some("what is on the door"));
    names.extend(has(Role::Enclosure).then_some("the enclosure"));
    let back = if has(Role::Door) { "Door" } else { "Enclosure" };
    let list = match names.as_slice() {
        [all @ .., last] if !all.is_empty() => format!("{} and {last}", all.join(", ")),
        all => all.concat(),
    };
    let words = format!("{on_it}Hidden, so that {} can be seen: {list}. Click {back} in the list to show them again.", subject.name());
    Ok((words, Some(format!("{back} hidden"))))
}
