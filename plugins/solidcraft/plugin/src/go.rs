//! The entry `goto`: keep the row clicked for the ribbon, and show its part.
//!
//! # Semantics
//! - A click on a row while a part is selected in 3D that is nothing of the panel, or is one of several the row has, is the click before
//!   Assign/Unassign: the part stays selected. A double-click always goes.
//! - A part that an earlier click on a row selected, and that was unassigned since, is no part the person chose for this row: a row with a
//!   part of its own goes to that, so that the next press does not put the one on the other.
//! - The rows are in three lists and only the last click counts, whichever it was in: it is what the buttons take, and what the line under the
//!   devices names. The lists clicked before it lose their blue row (`list`).
//! - An agent names a `device` instead, which is kept as a row clicked is, and its group is opened. No row is blue then.
//! - A click on a group's row opens or closes it, and one on the first row of the devices does nothing. Neither is a pick for the buttons, which then have none, and neither changes anything in 3D.
//! - A click on an empty row does nothing at all: the row picked before stays the buttons'.
//! - The part is selected and seen from the front, with the half of the cabinet it is of: for one inside, the outside is hidden, and for one
//!   outside, the inside (`seen`). Rows of parts in both halves show the inside and all of the parts. SolidCraft has no way for a plugin
//!   to look past a part without that, and each change of what is hidden is an undo step; a click that changes nothing of it adds none.
//! - The rows **Rails** and **Trunking** go to all the components they have. Free parts that are selected, one or several, stay selected for
//!   Assign/Unassign.
//! - A rail is gone to as a part of its face is, with its own bodies selected and all of it in view, with the devices on it.
//! - A click on any row but a group's puts the tags in 3D right too, text, place and what is hidden, in the same step (`execute`).
//!
//! Excludes: which part it is (`links`) and where a device is located (`location`).

use std::collections::BTreeSet;

use serde_json::{Value, json};

use crate::block::Block;
use crate::design::{self, Built};
use crate::links::{self, Links, Selected, Subject};
use crate::list::{Click, Pane};
use crate::pick::{self, Pick};
use crate::role::Role;
use crate::seen::{self, Half};
use crate::{Error, Host, list, waiting};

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
    // The panel of the row clicked.
    let pane = word("panel").and_then(Pane::of_panel);
    let row = word("row").map(|row| if pane.is_some() { list::own_id(row) } else { row });
    let named = word("device").or(row).ok_or_else(|| Error::invalid("device", "name the device to go to: its tag or its id"))?;
    if let Some(click) = list::click(named) {
        if matches!(click, Click::Empty) {
            // It is blue now besides the row picked, so the next pick has to clear it.
            pick::change(host, |k| k.blue.extend(pane))?;
            return Ok(json!({}));
        }
        pick::change(host, |k| k.blue_only_in(pane))?;
        return group(host, &click, params["event"] == "edit");
    }
    // Kept first: after a click on a row that is gone, a button must not take the row before it.
    pick::keep(host, Pick { row: named.to_string(), done: BTreeSet::new() })?;
    pick::change(host, |k| k.blue_only_in(pane))?;
    if waiting::file_of(named).is_some() {
        return Ok(json!({"said": "Press Import/Refresh to bring the devices of that panel into this design."}));
    }
    let l = links::links(host)?;
    let subject = links::named_by(&l, named)?;
    let group = subject.group();
    pick::change(host, |k| k.open.extend(group))?;
    let (name, short, about) = (subject.name(), subject.short(), subject.about(&l));
    let parts = subject.parts(&l);
    let say = |words: String| format!("{about} {words}").trim().to_string();
    let used = pick::kept(host)?.used;
    if let Subject::Rail(rail) = &subject {
        let items: Vec<Value> = rail.run.bodies.iter().map(|b| json!({"type": "body", "name": b})).collect();
        host.run("drawing.close", &json!({}))?;
        host.run("select.set", &json!({"items": items}))?;
        let (seen, next) = look(host, &l, &subject, &[])?;
        links::fill(host, &l, Some(status_of(short, next)))?;
        return Ok(json!({"selected": rail.run.bodies, "said": say(seen)}));
    }
    if matches!(subject, Subject::Runs(_))
        && let Ok(chosen) = links::selected_all(host, &l)?
        && !chosen.is_empty()
        && chosen.iter().all(|(p, _)| l.is_free(p))
        && (parts.is_empty() || params["event"] == "select" && !chosen.iter().any(|(p, _)| used.contains(&p.id)))
    {
        let words = say(format!("{} selected: press Assign/Unassign to have {} as {name}.", links::are(&chosen), links::it(chosen.len())));
        links::fill(host, &l, Some(format!("{short}: ready to assign")))?;
        return Ok(json!({"selected": [], "said": words}));
    }
    if (params["event"] == "select" || parts.is_empty())
        && matches!(subject, Subject::Wanted(_))
        && let Selected::One(p, _) = links::selected(host, &l)?
        && (l.is_free(p) && (parts.is_empty() || !used.contains(&p.id)) || parts.len() > 1 && parts.iter().any(|q| q.id == p.id))
    {
        let or = if parts.is_empty() { String::new() } else { format!(", or double-click {name} to go to the part it has") };
        let words = say(format!("`{}` is selected: press Assign/Unassign to make it {name}{or}.", p.name));
        links::fill(host, &l, Some(format!("{short}: ready to assign")))?;
        return Ok(json!({"selected": [], "said": words}));
    }
    if parts.is_empty() {
        let (how, status) = match subject {
            Subject::Runs(_) => {
                (format!("Select each component that holds {}, click {name} and press Assign/Unassign.", name.to_lowercase()), "select the parts")
            }
            _ => (format!("{name} has no part yet. Select the part in 3D, click {name} and press Assign/Unassign."), "select its part"),
        };
        let words = say(how);
        links::fill(host, &l, Some(format!("{short}: {status}")))?;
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
    links::fill(host, &l, Some(status_of(short, trouble.map(|t| t.brief).or(next))))?;
    Ok(json!({"selected": parts.iter().map(|p| p.id).collect::<Vec<_>>(), "said": words}))
}

/// The line under the devices after a click on `short`, with `news`, if there is any. The name is first, as a narrow panel cuts off the end.
fn status_of(short: &str, news: Option<String>) -> String {
    news.map_or_else(|| format!("{short} selected"), |news| format!("{short}: {news}"))
}

/// Open or close the group clicked, if it is one. The second click of a double-click comes as an event of its own, `is_second`, and does nothing.
fn group(host: &mut dyn Host, click: &Click, is_second: bool) -> Result<Value, Error> {
    if is_second {
        return Ok(json!({}));
    }
    pick::change(host, |k| {
        // The line under the devices must not go on naming what is picked no more.
        if k.pick.take().is_some() {
            k.status.clear();
        }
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

/// Look at the placements `paths` of `subject` from the front, with the half of the cabinet they are of. What to say of it, and in the panel.
fn look(host: &mut dyn Host, l: &Links, subject: &Subject, paths: &[Vec<i64>]) -> Result<(String, Option<String>), Error> {
    let design = design::read(host, &l.enclosure, &l.locations)?;
    let mut paths: Vec<Vec<Value>> = paths.iter().map(|p| p.iter().map(|o| json!(o)).collect()).collect();
    let rail = if let Subject::Rail(r) = subject { Some(*r) } else { None };
    paths.extend(rail.map(|r| r.run.assigned.clone()));
    let is_asked = |c: &&Built| paths.contains(&c.path);
    // A part that is nothing of this export is no reason to hide anything of the inside.
    let mut asked = design.built.iter().filter(is_asked).peekable();
    let side = if asked.peek().is_some() && asked.all(Built::is_outside) { Half::Outside } else { Half::Inside };
    let is_hiding = seen::show(host, &design, side, &paths)?;
    let mut on_it: Vec<String> = Vec::new();
    let blocks: Vec<Block> = match rail {
        None => design.built.iter().filter(is_asked).filter_map(Built::block).collect(),
        Some(r) => {
            let stands = |c: &&Built| {
                let is_there = c.role == Role::Device && c.location.side == r.run.side;
                is_there && c.block().is_some_and(|b| r.run.carries(&r.run.side.flat_box(&b)).is_some())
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
    if !is_hiding {
        return Ok((on_it.trim_end().into(), None));
    }
    let hidden = side.other().name().to_lowercase();
    let words = format!("{on_it}The {hidden} of the cabinet is hidden: Show inside/outside, in the tab View, changes over.");
    Ok((words, Some(format!("{hidden} hidden"))))
}
