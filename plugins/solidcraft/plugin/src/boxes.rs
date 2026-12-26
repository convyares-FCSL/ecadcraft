//! The entry `make-box`: a box for a device that has no part, the only shape the plugin makes.
//!
//! # Semantics
//! - It has the device's size from ECAD, turned as ECAD has it on its face, and is assigned to it. It is called by the tag and carries
//!   the part number. A device with no size gets none, and the person is told.
//! - **At ECAD's place** it stands on the plate or on the rail there, measured from the plate's bottom left corner as it is in 3D. On
//!   the door its front stands [`BEFORE_DOOR_MM`] before the door and the rest goes through it, as a push button does; what lies wholly behind
//!   the door would not be exported.
//! - With no place in ECAD, or with that face not in 3D to measure from, it stands beside all there is, and the message says which.
//! - Only a box at ECAD's place has 3D agree with ECAD (`record`).
//!
//! Excludes: the cabinet's own parts, rails and trunking, which a person draws or takes from their maker.

use serde_json::{Value, json};

use crate::block::Block;
use crate::design;
use crate::links::{self, Subject};
use crate::record;
use crate::role::Role;
use crate::sheet::{Sheet, Sheets};
use crate::{Error, Host, export, kept};

/// The room between a box with no place and all there is.
const BESIDE_MM: f64 = 20.0;
/// How far a box on the door stands before it, or half its depth when that is less.
const BEFORE_DOOR_MM: f64 = 10.0;
/// Smallest side made, so a device with a side of nothing still has a body.
const MIN_SIDE_MM: f64 = 0.1;

/// `make-box`: make the device picked a box and assign it.
///
/// # Errors
/// `invalid-input` when no device is picked, or it has a part; whatever a command refuses.
pub(crate) fn make_box(host: &mut dyn Host) -> Result<Value, Error> {
    let mut document = record::document(host)?;
    let panel = record::panel(&document)?;
    let l = links::links(host)?;
    let (subject, _) = links::picked(host, &l)?;
    let w = match subject {
        Subject::Wanted(w) if w.role == Role::Device => w,
        Subject::Rail(r) => return Err(Error::invalid("device", format!("{} is a rail and no device: a box is made for a device only", r.name))),
        other => return Err(Error::invalid("device", format!("{} is no device: a box is made for a device only", other.name()))),
    };
    if let Some(p) = l.parts_of(w).first() {
        return Err(Error::invalid("device", format!("{} has a part, `{}`: press Assign/Unassign first to give it a box", w.name(), p.name)));
    }
    let device = record::devices(&panel).find(|d| d["id"] == w.id.as_str()).cloned().unwrap_or_default();
    let exported = &device["exported"];
    let Some([width, height, depth]) = export::sizes::<3>(&exported["size"]) else {
        let words = format!(
            "{} has no size in ECADCraft, so no box was made. Give it a size there and import again, or put a part of your own here and assign it.",
            w.name()
        );
        return Ok(json!({"changed": false, "status": format!("{} has no size", w.name()), "message": words}));
    };
    let place = &exported["placement"];
    let turn = place["turn"].as_u64().unwrap_or(0);
    let on_face = if turn % 180 == 90 { [height, width] } else { [width, height] };
    let size = [on_face[0], depth, on_face[1]].map(|v| v.max(MIN_SIDE_MM));

    let design = design::read(host, &l.enclosure, &l.locations)?;
    let sheets = Sheets::of(&design.built);
    let is_on_door = place["face"] == "door";
    let sheet = if is_on_door { &sheets.door } else { &sheets.plate };
    let at = export::sizes::<2>(&place["at"]);
    let (corner, why) = match (at, sheet) {
        (Some(at), Sheet::At(face)) => {
            let front = if is_on_door {
                face.min[1] - BEFORE_DOOR_MM.min(size[1] / 2.0)
            } else {
                face.min[1] - place["off"].as_f64().unwrap_or(0.0) - size[1]
            };
            ([face.min[0] + at[0] - size[0] / 2.0, front, face.min[2] + at[1] - size[2] / 2.0], None)
        }
        (Some(_), _) => (
            beside(design.all.as_ref(), size),
            Some(if is_on_door { "the door is not assigned, or stands open" } else { "the mounting plate is not assigned" }),
        ),
        (None, _) => (beside(design.all.as_ref(), size), Some("it had no place in ECADCraft when the panel was exported last")),
    };

    let made = host.run("component.create", &json!({"name": w.name(), "parent": 0, "activate": true}))?;
    let component = made.get("component").cloned().ok_or_else(|| Error::command("component.create", "its reply names no component"))?;
    host.run(
        "solid.box",
        &json!({"length": size[0], "width": size[1], "height": size[2], "corner": corner, "name": w.name(), "body_name": w.name()}),
    )?;
    let mut meta = json!({"component": component, "properties": links::link_as_made(&l, w)});
    if let Some(number) = exported["manufacturer_part_no"].as_str() {
        meta["part_number"] = json!(number);
    }
    host.run("component.metadata.set", &meta)?;
    host.run("component.activate", &json!({"component": design.active}))?;
    // The part it had before is gone, and with it what was known of its lines.
    let mut is_new = kept::forget(&mut document, &w.id);
    if why.is_none() {
        let agreed = json!({"face": place["face"], "at": place["at"], "turn": turn});
        let kept = document["panel"]["devices"].as_array_mut().into_iter().flatten().find(|d| d["id"] == w.id.as_str());
        if let Some(d) = kept {
            d["agreed"] = agreed;
            is_new = true;
        }
    }
    if is_new {
        host.run("storage.set", &json!({"document": document}))?;
    }
    let shown = [width, height, depth].map(|v| v.to_string()).join(" \u{d7} ");
    let words = match why {
        None => format!("Made a box of {shown} mm for {} at its place in ECADCraft.", w.name()),
        Some(why) => format!("Made a box of {shown} mm for {} beside the cabinet, as {why}.", w.name()),
    };
    Ok(
        json!({"device": w.id, "component": component, "changed": true, "at_ecad_place": why.is_none(), "status": format!("Box made for {}", w.name()), "message": words}),
    )
}

/// The corner of a box of `size` to the right of `all`, on its floor and level with its back.
fn beside(all: Option<&Block>, size: [f64; 3]) -> [f64; 3] {
    all.map_or([0.0; 3], |b| [b.max[0] + BESIDE_MM, b.max[1] - size[1], b.min[2]])
}
