//! The entry `make-box`: a box for a device or a fitted plate that has no part, the only shape the plugin makes.
//!
//! # Semantics
//! - It has the device's size from ECAD, turned as ECAD has it on its face, and is assigned to it. It is called by the tag and carries
//!   the part number. A device with no size gets none, and the person is told.
//! - **At ECAD's place** it stands on its face or on the rail there, measured from the face's bottom left corner as it is in 3D. One that goes
//!   through its face, as a push button does, stands with what ECAD has as its depth behind the face behind it. While that is not typed, its front
//!   stands [`BEFORE_MM`] before the face; what lies wholly behind the door would not be exported.
//! - **A fitted plate** has the width and height ECAD has and is [`PLATE_MM`] thick, as ECAD keeps no thickness. It lies on its face, on the inside
//!   of a wall from the wall's outer side, as nobody says how thick the wall is. It has no holes: the message says how many ECAD has in it.
//! - With no place in ECAD, or with that face not in 3D to measure from, it stands beside all there is, and the message says which.
//! - Only a device's box at ECAD's place has 3D agree with ECAD (`record`).
//! - With a plate that does not lie flat across the design's Front (`front`) no box is made, as no place is where it seems.
//!
//! Excludes: the cabinet's own parts, rails and trunking, which a person draws or takes from their maker.

use serde_json::{Value, json};

use crate::block::Block;
use crate::design;
use crate::entries::count;
use crate::facing::Side;
use crate::front;
use crate::links::{self, Subject, Wanted};
use crate::record;
use crate::role::Role;
use crate::sheet::Sheets;
use crate::{Error, Host, export, kept};

/// The room between a box with no place and all there is.
const BESIDE_MM: f64 = 20.0;
/// How far a box that goes through its face stands before it, or half its depth when that is less.
const BEFORE_MM: f64 = 10.0;
/// Smallest side made, so a device with a side of nothing still has a body.
const MIN_SIDE_MM: f64 = 0.1;
/// How thick a fitted plate is made.
const PLATE_MM: f64 = 2.0;

/// What a box is made of: what ECAD says of the device or the fitted plate.
struct Asked {
    /// Width, height and depth.
    size: [f64; 3],
    /// The face it is on and its middle there.
    on: Option<(Side, [f64; 2])>,
    turn: u64,
    /// How far its front stands before the face.
    before: f64,
    part_number: Value,
}

/// `w` as the record `panel` has it, or in words why no box can be made.
fn asked(panel: &Value, w: &Wanted) -> Result<Asked, String> {
    if w.role == Role::FittedPlate {
        let plate = record::fitted_plates(panel).find(|p| p["id"] == w.id.as_str()).cloned().unwrap_or_default();
        let [width, height] = export::sizes::<2>(&plate["size"])
            .ok_or_else(|| format!("This design does not know the size of {} yet: press Import/Refresh, then Make box again.", w.name()))?;
        return Ok(Asked {
            size: [width, height, PLATE_MM],
            on: plate["face"].as_str().and_then(Side::of_word).zip(export::sizes::<2>(&plate["at"])),
            turn: 0,
            before: PLATE_MM,
            part_number: plate["exported"]["manufacturer_part_no"].clone(),
        });
    }
    let device = record::devices(panel).find(|d| d["id"] == w.id.as_str()).cloned().unwrap_or_default();
    let exported = &device["exported"];
    let size = export::sizes::<3>(&exported["size"]).ok_or_else(|| {
        format!(
            "{} has no size in ECADCraft, so no box was made. Give it a size there and import again, or put a part of your own here and assign it.",
            w.name()
        )
    })?;
    let (place, deep) = (&exported["placement"], size[2].max(MIN_SIDE_MM));
    let before = if exported["goes_through"] == true {
        exported["behind"].as_f64().map_or(BEFORE_MM.min(deep / 2.0), |behind| (deep - behind).max(0.0))
    } else {
        deep + place["off"].as_f64().unwrap_or(0.0)
    };
    Ok(Asked {
        size,
        on: place["face"].as_str().and_then(Side::of_word).zip(export::sizes::<2>(&place["at"])),
        turn: place["turn"].as_u64().unwrap_or(0),
        before,
        part_number: exported["manufacturer_part_no"].clone(),
    })
}

/// `make-box`: make the device or the fitted plate picked a box and assign it.
///
/// # Errors
/// `invalid-input` when neither is picked, or it has a part; `unsupported` with a plate that does not lie across the front; whatever a command refuses.
pub(crate) fn make_box(host: &mut dyn Host) -> Result<Value, Error> {
    let mut document = record::document(host)?;
    let panel = record::panel(&document)?;
    let l = links::links(host)?;
    let (subject, _) = links::picked(host, &l)?;
    let w = match subject {
        Subject::Wanted(w) if matches!(w.role, Role::Device | Role::FittedPlate) => w,
        Subject::Rail(r) => {
            return Err(Error::invalid("device", format!("{} is a rail and no device: a box is made for a device or a fitted plate", r.name)));
        }
        other => return Err(Error::invalid("device", format!("{} is no device: a box is made for a device or a fitted plate", other.name()))),
    };
    if let Some(p) = l.parts_of(w).first() {
        return Err(Error::invalid("device", format!("{} has a part, `{}`: press Assign/Unassign first to give it a box", w.name(), p.name)));
    }
    let asked = match asked(&panel, w) {
        Ok(asked) => asked,
        Err(words) => return Ok(json!({"changed": false, "message": words})),
    };
    let [width, height, depth] = asked.size;
    let on_face = if asked.turn % 180 == 90 { [height, width] } else { [width, height] };
    let size = [on_face[0], depth, on_face[1]].map(|v| v.max(MIN_SIDE_MM));

    let design = design::read(host, &l.enclosure, &l.locations)?;
    if let Some(why) = front::misfit(&design.built) {
        return Err(Error::Unsupported(format!("no box was made, as {why}. Then press Make box again")));
    }
    let sheets = Sheets::of(&design.built);
    let at_place = asked.on.and_then(|(side, at)| {
        let face = sheets.face(side)?;
        let low = side.flat_box(face).min;
        let deep = size[1];
        let front = side.plane(face) + asked.before;
        let middle = [low[0] + at[0], low[1] + at[1]];
        let ends = [-0.5, 0.5].map(|s| [middle[0] + s * size[0], middle[1] + s * size[2], front - (0.5 - s) * deep]);
        Some(ends.map(|p| side.in_design(p)))
    });
    let (corner, size, why) = match (at_place, asked.on) {
        (Some([a, b]), _) => ([0, 1, 2].map(|k| a[k].min(b[k])), [0, 1, 2].map(|k| (a[k] - b[k]).abs()), None),
        (None, on) => {
            let why = match on {
                None => "it had no place in ECADCraft when the panel was exported last",
                Some((Side::Plate, _)) => "the mounting plate is not assigned",
                Some((side, _)) if side.is_door() => "the door is not assigned, or stands open",
                Some(_) => "the enclosure is not assigned",
            };
            (beside(design.all.as_ref(), size), size, Some(why))
        }
    };

    let made = host.run("component.create", &json!({"name": w.name(), "parent": 0, "activate": true}))?;
    let component = made.get("component").cloned().ok_or_else(|| Error::command("component.create", "its reply names no component"))?;
    host.run(
        "solid.box",
        &json!({"length": size[0], "width": size[1], "height": size[2], "corner": corner, "name": w.name(), "body_name": w.name()}),
    )?;
    let mut meta = json!({"component": component, "properties": links::link_as_made(&l, w)});
    if let Some(number) = asked.part_number.as_str() {
        meta["part_number"] = json!(number);
    }
    host.run("component.metadata.set", &meta)?;
    host.run("component.activate", &json!({"component": design.active}))?;
    // The part it had before is gone, and with it what was known of its lines.
    let mut is_new = kept::forget(&mut document, &w.id);
    if let (None, Some((side, at))) = (why, asked.on) {
        let agreed = json!({"face": side.word(), "at": at, "turn": asked.turn});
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
    let mut words = match why {
        None => format!("Made a box of {shown} mm for {} at its place in ECADCraft.", w.name()),
        Some(why) => format!("Made a box of {shown} mm for {} beside the cabinet, as {why}.", w.name()),
    };
    if w.role == Role::FittedPlate {
        words.push_str(&format!(" It is {PLATE_MM} mm thick, as ECADCraft keeps no thickness."));
        let holes = record::cut_outs(&panel).filter(|c| c["plate"] == w.id.as_str()).count();
        if holes > 0 {
            let (them, are) = (links::it(holes), if holes == 1 { "it is" } else { "they are" });
            words.push_str(&format!(" ECADCraft has {} in it: cut {them} in the box, or {are} not exported.", count(holes, "cut-out", "cut-outs")));
        }
    }
    Ok(json!({"device": w.id, "component": component, "changed": true, "at_ecad_place": why.is_none(), "message": words}))
}

/// The corner of a box of `size` to the right of `all`, on its floor and level with its back.
fn beside(all: Option<&Block>, size: [f64; 3]) -> [f64; 3] {
    all.map_or([0.0; 3], |b| [b.max[0] + BESIDE_MM, b.max[1] - size[1], b.min[2]])
}
