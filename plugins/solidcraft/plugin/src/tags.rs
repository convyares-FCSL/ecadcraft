//! The tags of the devices in the 3D view: a SolidCraft note at the part of each device that is assigned.
//!
//! # Semantics
//! - They are there unless the person has turned them off. That choice, or the id of each device's note, is kept in the design, so an undo takes
//!   both back together. A design in which nobody chose has them from the first time they are put right with a device assigned, and until then keeps nothing of
//!   them. Off deletes them. The cabinet's own parts have none, nor has a device with no tag, no body or more than one part.
//! - A note stands at the middle of the front of its part's box, as the part was when it was last put right: SolidCraft moves no note with a
//!   part. [`put_right`] makes text, place and being hidden right again, whoever changed them. It writes only what differs, as SolidCraft makes
//!   an undo step of an update that changes nothing.
//! - A tag is hidden while its part is, and while the door is shown shut and its device is not on the door: SolidCraft draws a note over
//!   everything, so it would show on the door. Which devices are on the door `standing` says, as for going to a part. A door that does
//!   not lie flat across the front is open and hides nothing. [`follow`] does that alone, for a run that shows and hides parts.
//! - A note is the plugin's own by its id alone, and SolidCraft gives no id twice in a design. No other note is ever changed.
//! - `export` draws bodies, and a note is none.
//!
//! Excludes: when they are put right (the entries, in `execute`).

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Value, json};

use crate::design::{self, Built, Design};
use crate::panel_drawing::rounded;
use crate::record::{self, Held};
use crate::role::Role;
use crate::standing::{self, Sheet};
use crate::{Error, Host, export};

/// Where the plugin's document keeps the note of each device, by the device's id, or `false` when the person turned them off.
const KEY: &str = "tags";

/// A note as it is, or is to be.
#[derive(Debug, Clone, PartialEq)]
struct Note {
    text: String,
    at: [f64; 3],
    is_hidden: bool,
}

/// What was done to the tags.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Done {
    pub(crate) is_changed: bool,
    /// Why some are missing, in a sentence.
    pub(crate) trouble: Option<String>,
}

/// Whether they are on in the design whose plugin document is `document`.
pub(crate) fn is_on(document: &Value) -> bool {
    document[KEY] != false
}

/// The note of each device that has one.
fn kept(document: &Value) -> BTreeMap<String, i64> {
    document[KEY].as_object().into_iter().flatten().filter_map(|(device, id)| Some((device.clone(), id.as_i64()?))).collect()
}

/// Every note of the design, by its id.
fn notes(host: &mut dyn Host) -> Result<BTreeMap<i64, Note>, Error> {
    let listed = host.run("note.list", &json!({}))?;
    let note = |n: &Value| {
        let at = [0, 1, 2].map(|k| rounded(n["anchor"][k].as_f64().unwrap_or(f64::NAN)));
        Some((n["id"].as_i64()?, Note { text: n["text"].as_str().unwrap_or_default().into(), at, is_hidden: n["hidden"] == true }))
    };
    Ok(listed["notes"].as_array().into_iter().flatten().filter_map(note).collect())
}

/// What is in view now.
struct Sight {
    /// The bodies that are not shown.
    unseen: BTreeSet<String>,
    plate: Sheet,
    door: Sheet,
    is_door_shown: bool,
}

impl Sight {
    fn of(host: &mut dyn Host, design: &Design) -> Result<Sight, Error> {
        let (plate, door) = export::sheets(&design.built);
        let mut sight = Sight { unseen: unseen(host)?, plate, door, is_door_shown: false };
        sight.is_door_shown = design.built.iter().any(|b| b.role == Role::Door && !b.bodies.is_empty() && !sight.is_unseen(b));
        Ok(sight)
    }

    fn is_unseen(&self, part: &Built) -> bool {
        !part.bodies.is_empty() && part.bodies.iter().all(|b| self.unseen.contains(&b.counted.name))
    }

    /// Whether the tag at `part` is to be hidden.
    fn hides(&self, part: &Built) -> bool {
        let is_shut = self.is_door_shown && matches!(self.door, Sheet::At(_));
        self.is_unseen(part) || is_shut && !part.block().is_some_and(|b| standing::is_on_door(&b, &self.plate, &self.door))
    }
}

/// The bodies that are not shown now.
fn unseen(host: &mut dyn Host) -> Result<BTreeSet<String>, Error> {
    let looked = host.run("document.inspect", &json!({"bodies": true, "history": false, "timeline": false, "measure": false}))?;
    let bodies = looked["bodies"].as_array().into_iter().flatten();
    Ok(bodies.filter(|b| b["visible"] == false).filter_map(|b| b["name"].as_str().map(str::to_string)).collect())
}

/// The one part of the device `id` in `design`, or `None` when there is no other number of them.
fn part_of<'a>(design: &'a Design, id: &str) -> Option<&'a Built> {
    let mut of = design.built.iter().filter(|b| b.role == Role::Device && b.device.as_deref() == Some(id));
    of.next().filter(|_| of.next().is_none())
}

/// The note each device of the record `panel` is to have.
fn wanted(panel: &Value, design: &Design, sight: &Sight) -> BTreeMap<String, Note> {
    let note = |d: &Value| {
        let (id, tag) = (d["id"].as_str()?, d["tag"].as_str().filter(|t| !t.is_empty())?);
        let part = part_of(design, id)?;
        let block = part.block()?;
        let [x, _, z] = block.centre();
        let at = [x, block.min[1], z].map(rounded);
        Some((id.to_string(), Note { text: tag.into(), at, is_hidden: sight.hides(part) }))
    };
    record::devices(panel).filter_map(note).collect()
}

fn keep(host: &mut dyn Host, mut document: Value, tags: Value) -> Result<(), Error> {
    document[KEY] = tags;
    host.run("storage.set", &json!({"document": document})).map(|_| ())
}

/// Turn them on or off, as the person chose; on puts them right too.
///
/// # Errors
/// As [`put_right`].
pub(crate) fn turn(host: &mut dyn Host, on: bool) -> Result<Done, Error> {
    let document = record::document(host)?;
    if on {
        return write(host, document);
    }
    if !is_on(&document) {
        return Ok(Done::default());
    }
    let there = notes(host)?;
    for id in kept(&document).values().filter(|id| there.contains_key(id)) {
        host.run("note.delete", &json!({"note": id}))?;
    }
    keep(host, document, json!(false))?;
    Ok(Done { is_changed: true, trouble: None })
}

/// Make the tags right for the parts as they stand now, if they are on.
///
/// # Errors
/// Whatever a command refuses, but for a note that cannot be added: that is told as trouble, as what the run did besides is good.
pub(crate) fn put_right(host: &mut dyn Host) -> Result<Done, Error> {
    let document = record::document(host)?;
    if is_on(&document) { write(host, document) } else { Ok(Done::default()) }
}

/// Write what differs, and that they are on when they were off, also when no device has a part yet.
fn write(host: &mut dyn Host, document: Value) -> Result<Done, Error> {
    let was_off = !is_on(&document);
    let Held::Panel(panel) = record::held(&document) else {
        // There is no device to tag, and what an earlier plugin made is left as it is.
        if was_off {
            keep(host, document, json!({}))?;
        }
        return Ok(Done { is_changed: was_off, trouble: None });
    };
    let wanted = match panel["enclosure"].as_str() {
        Some(enclosure) => {
            let design = design::read(host, enclosure)?;
            let sight = Sight::of(host, &design)?;
            wanted(&panel, &design, &sight)
        }
        None => BTreeMap::new(),
    };
    let (before, there) = (kept(&document), notes(host)?);
    let mut now = BTreeMap::new();
    let mut done = Done { is_changed: was_off, trouble: None };
    for (device, id) in before.iter().filter(|(_, id)| there.contains_key(id)) {
        if wanted.contains_key(device) {
            now.insert(device.clone(), *id);
        } else {
            host.run("note.delete", &json!({"note": id}))?;
            done.is_changed = true;
        }
    }
    for (device, note) in &wanted {
        let args = json!({"text": note.text, "anchor": note.at, "hidden": note.is_hidden});
        if let Some(id) = now.get(device) {
            if there.get(id) != Some(note) {
                let mut args = args;
                args["note"] = json!(id);
                host.run("note.update", &args)?;
                done.is_changed = true;
            }
            continue;
        }
        match host.run("note.add", &args) {
            Ok(made) => {
                let id = made["note"].as_i64().ok_or_else(|| Error::command("note.add", "its reply names no note"))?;
                now.insert(device.clone(), id);
                done.is_changed = true;
            }
            Err(Error::Command { reason, .. }) => {
                let left = wanted.keys().filter(|d| !now.contains_key(*d)).count();
                done.trouble = Some(format!("{left} of the tags in 3D could not be made: {}.", reason.trim_end_matches('.')));
                break;
            }
            Err(e) => return Err(e),
        }
    }
    if was_off || now != before {
        keep(host, document, json!(now))?;
        done.is_changed = true;
    }
    Ok(done)
}

/// Hide the tags that are not to be seen as things stand now and show the others, if they are on; `design` is the design as it stands.
///
/// # Errors
/// Whatever a command refuses.
pub(crate) fn follow(host: &mut dyn Host, design: &Design) -> Result<(), Error> {
    let kept = kept(&record::document(host)?);
    if kept.is_empty() {
        return Ok(());
    }
    let (there, sight) = (notes(host)?, Sight::of(host, design)?);
    for (device, id) in &kept {
        let (Some(note), Some(part)) = (there.get(id), part_of(design, device)) else { continue };
        let is_hidden = sight.hides(part);
        if note.is_hidden != is_hidden {
            host.run("note.update", &json!({"note": id, "hidden": is_hidden}))?;
        }
    }
    Ok(())
}
