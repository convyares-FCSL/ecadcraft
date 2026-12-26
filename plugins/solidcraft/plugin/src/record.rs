//! What the design keeps of the panel it holds: ECAD's data as the last import brought it, in the plugin's own data.
//!
//! # Semantics
//! - One design holds one panel. The record has the exchange file's version and fingerprint, the project, the enclosure, its location
//!   and size, whether it has a door, the cut-outs, where in the exchange folder it was read from, and of each device its id, tag,
//!   description, location, place, size and part. It says nothing of 3D: which part is which device is on the parts (`links`).
//! - A device's `agreed` is ECAD's place for it while 3D has taken that one, which only a box made there does (`boxes`). Another import
//!   leaves it as it is while ECAD has taken no drawing since, and takes it off after that.
//! - [`RECORD`] is this record's own version. A design with another was made by a plugin that drew the panel itself, and is refused in
//!   words ([`Held::Older`]).

use serde_json::{Value, json};

use crate::exchange::{self, Exchange, Run};
use crate::panel_drawing::{rounded, text};
use crate::waiting::Place;
use crate::{Error, Host};

/// The version of the record.
const RECORD: u64 = 2;

/// What a design holds.
pub(crate) enum Held {
    Nothing,
    /// A record this plugin does not read.
    Older,
    Panel(Value),
}

/// Why a design with an older record is not used, and what to do.
pub(crate) const OLDER: &str = "this design was built by an earlier version of the ECAD plugin, which drew the panel itself: open the cabinet as it was before that import, or copy its parts into a new design, and import the panel there";

/// Everything the plugin keeps in the design: `panel` and the views `export` drew.
///
/// # Errors
/// Whatever the command refuses.
pub(crate) fn document(host: &mut dyn Host) -> Result<Value, Error> {
    let kept = host.run("storage.get", &json!({}))?["document"].take();
    Ok(if kept.is_object() { kept } else { json!({}) })
}

/// The panel in `document`.
pub(crate) fn held(document: &Value) -> Held {
    let panel = &document["panel"];
    if panel.is_null() {
        Held::Nothing
    } else if panel["record"] != RECORD || panel["version"] != exchange::VERSION {
        Held::Older
    } else {
        Held::Panel(panel.clone())
    }
}

/// The panel in `document`, for an entry that needs one.
///
/// # Errors
/// `unsupported` with none, or with an older record.
pub(crate) fn panel(document: &Value) -> Result<Value, Error> {
    match held(document) {
        Held::Panel(p) => Ok(p),
        Held::Older => Err(Error::Unsupported(OLDER.into())),
        Held::Nothing => Err(Error::Unsupported("no panel is imported in this design: press Import/Refresh first".into())),
    }
}

/// Device `d`'s place, size and part as the export gives them: what it does not give is left out. Lengths are to 0.001 mm.
fn exported(x: &Exchange, d: &exchange::Device) -> Value {
    let mut o = json!({});
    if let Some(p) = &d.placement {
        o["placement"] = json!({"face": p.face.word(), "at": p.at.map(rounded), "turn": p.turn});
        if let Some(r) = &p.rail {
            o["placement"]["rail"] = json!(r);
            if let Some(Run::Rail { profile, .. }) = x.run(r) {
                o["placement"]["off"] = json!(profile.section().1);
            }
        }
    }
    if let Some(s) = d.size {
        o["size"] = json!(s.map(rounded));
    }
    for (key, words) in [("manufacturer", &d.part.manufacturer), ("manufacturer_part_no", &d.part.manufacturer_part_no)] {
        if let Some(w) = words.as_deref().and_then(text) {
            o[key] = json!(w);
        }
    }
    o
}

/// The devices of the record `panel`.
pub(crate) fn devices(panel: &Value) -> impl Iterator<Item = &Value> {
    panel["devices"].as_array().into_iter().flatten()
}

/// The record of `x`, read from `place`, in a design that held `before`.
pub(crate) fn of(x: &Exchange, place: Option<&Place>, before: Option<&Value>) -> Value {
    let same_drawing = before.filter(|b| b["drawing_taken"] == json!(x.drawing_taken));
    let agreed = |id: &str| same_drawing.and_then(|b| devices(b).find(|d| d["id"] == id)).map_or(Value::Null, |d| d["agreed"].clone());
    let devices: Vec<Value> = (x.devices.iter())
        .map(|d| {
            json!({
                "id": d.id, "location": d.location, "tag": d.tag, "description": d.description, "exported": exported(x, d), "agreed": agreed(&d.id)
            })
        })
        .collect();
    let cut_outs = x.cut_outs.iter().map(|c| json!({"id": c.id, "face": c.face.word(), "at": c.at, "shape": c.shape.to_json()}));
    // A panel given as text has no place of its own, and goes back to where the design's came from.
    let place = place.map(Place::to_json).or_else(|| before.map(|b| b["place"].clone()));
    json!({
        "record": RECORD,
        "version": x.version,
        "fingerprint": x.fingerprint,
        "project": x.project.id,
        "drawing_taken": x.drawing_taken,
        "enclosure": x.enclosure.id,
        "location": x.location_name(),
        "location_id": x.enclosure.location.id,
        "size": x.enclosure.size,
        "has_door": x.enclosure.door.is_some(),
        "cut_outs": cut_outs.collect::<Vec<Value>>(),
        "devices": devices,
        "place": place,
    })
}
