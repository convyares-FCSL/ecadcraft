//! The entries `location`, where the row picked is located, set by hand, and `auto-locate`, which measures where everything assigned stands.
//!
//! # Semantics
//! - **location** is a form with the twelve locations. It opens with the one the row has now, which `links` keeps for it whenever the
//!   list is filled, as SolidCraft gives what fills a form in too little time to read the design.
//! - It sets that of the device or the fitted plate picked. Rails and trunking have theirs on their component: the row of a rail stands for the
//!   component it is in, and the rows Rails and Trunking for those of theirs that are selected in 3D, or all with none of them selected.
//! - The enclosure, the door and the mounting plate are what the others are located on, and have none.
//!
//! - **auto-locate** gives every device and every fitted plate that has one part, and every component of rails or trunking, the face it stands at
//!   now (`standing`). What was set by hand is left, and what stands at no face keeps the location it has and is named. So is a component whose
//!   rails or pieces stand at different faces. What stands on a door that is open is on the outside or the inside of it.
//! - With a plate that does not lie flat across the design's Front (`front`) nothing is located, and what to do is said.
//! - It needs the enclosure, the door, when the panel has one in ECADCraft, and the plate. With all of them assigned it runs on the click.
//!   Else it changes nothing and opens the form of **auto-locate-with**, which asks for those that are missing, assigns them and goes on.
//!   One left empty there is done without. SolidCraft opens a form for an entry that has fields and none for one that has not, so they are two.
//! - A field takes a face or a body, as SolidCraft has none for a component: it stands for its component, as for `assign`. One that is something of
//!   the panel already is refused, as SolidCraft puts what is selected into the first field.
//!
//! Excludes: what a location is and where it is kept (`location`), and the measuring (`standing`).

use std::collections::BTreeSet;

use serde_json::{Value, json};

use crate::block::Block;
use crate::design::{self, Design};
use crate::entries::count;
use crate::facing::Side;
use crate::links::{self, Links, Part, Subject};
use crate::location::{self, Location};
use crate::role::Role;

use crate::sheet::{Sheet, Sheets};
use crate::{Error, Host, export, front, pick, rails, record, standing, stood};

/// The parameter of `location`.
const TO: &str = "location";
/// The entry that asks for the enclosure, the door and the plate, each by its role's word.
const ASKING: &str = "auto-locate-with";

/// What the form of `location` opens with: the location the row clicked has, and which row that is.
///
/// # Errors
/// Whatever SolidCraft refuses.
pub(crate) fn now(host: &mut dyn Host) -> Result<Value, Error> {
    Ok(match pick::kept(host)?.located {
        Some(at) => json!({TO: {"default": at.side.word(), "hint": format!("For {}, now {}.", at.name, location::on(at.side))}}),
        None => json!({TO: {"hint": "Click a device in the list first, then open this again."}}),
    })
}

/// Keep `at` on the component `p`, of rails or trunking.
fn keep_on(host: &mut dyn Host, p: &Part, at: Location) -> Result<(), Error> {
    host.run("component.metadata.set", &json!({"component": p.id, "properties": at.properties()})).map(|_| ())
}

/// The components that the row of `role` stands for: of those it has the ones selected in 3D, or all.
fn meant<'a>(host: &mut dyn Host, l: &'a Links, role: Role) -> Result<Vec<&'a Part>, Error> {
    let all = l.runs_of(role);
    let chosen = links::selected_all(host, l)?.unwrap_or_default();
    let some: Vec<&Part> = all.iter().copied().filter(|p| chosen.iter().any(|(c, _)| c.id == p.id)).collect();
    Ok(if some.is_empty() { all } else { some })
}

/// `location`: have the row picked located where the parameter says, by hand.
///
/// # Errors
/// `invalid-input` for another word, with no row picked, or for one that has no location; whatever a command refuses.
pub(crate) fn set(host: &mut dyn Host, params: &Value) -> Result<Value, Error> {
    let side = params[TO].as_str().and_then(Side::of_word);
    let side = side.ok_or_else(|| Error::invalid(TO, format!("say one of `{}`", Side::ALL.map(Side::word).join("`, `"))))?;
    let at = Location { side, is_by_hand: true };
    let l = links::links(host)?;
    let (subject, _) = links::picked(host, &l)?;
    let none = |why: String| Err(Error::invalid("device", why));
    let (name, was) = match &subject {
        Subject::Wanted(w) => {
            let Some(was) = l.location_of(w) else {
                return none(format!("{} is a part of the cabinet itself, which others are located on: click a device in the list", w.name()));
            };
            if was != at {
                let mut document = record::document(host)?;
                location::set(&mut document, &w.id, at);
                host.run("storage.set", &json!({"document": document}))?;
            }
            (w.name().to_string(), vec![was])
        }
        Subject::Stray(p) => return none(format!("`{}` is nothing of this export: assign it first", p.name)),
        Subject::Rail(_) | Subject::Runs(_) => {
            let parts = match &subject {
                Subject::Rail(r) => l.placed_at(&r.run.assigned).into_iter().collect(),
                Subject::Runs(role) => meant(host, &l, *role)?,
                Subject::Wanted(_) | Subject::Stray(_) => Vec::new(),
            };
            if parts.is_empty() {
                return none(format!("nothing is assigned as {} yet: assign it first", subject.name()));
            }
            for p in parts.iter().filter(|p| p.location != at) {
                keep_on(host, p, at)?;
            }
            let all = if let Subject::Rail(_) = subject { ", with all that is in it," } else { "" };
            (format!("{}{all}", links::quoted(&parts)), parts.iter().map(|p| p.location).collect())
        }
    };
    let (verb, it) = if was.len() == 1 { ("is", "it") } else { ("are", "them") };
    let words = format!("{name} {verb} located {} now, set by hand: Auto locate leaves {it} there.", location::on(side));
    Ok(json!({"located": side.word(), "changed": was.iter().any(|w| *w != at), "message": words}))
}

/// Which fields the form of `auto-locate-with` shows: those for what is not assigned.
///
/// # Errors
/// Whatever SolidCraft refuses.
pub(crate) fn asked(host: &mut dyn Host) -> Result<Value, Error> {
    let missing = pick::kept(host)?.missing;
    let mut fields = json!({});
    for role in Role::CABINET {
        fields[role.word()] = json!({"visible": missing.contains(role.word())});
    }
    Ok(fields)
}

/// `auto-locate`: measure where everything assigned stands, or ask for what that takes.
///
/// # Errors
/// As [`measure`].
pub(crate) fn auto_locate(host: &mut dyn Host) -> Result<Value, Error> {
    let l = links::links(host)?;
    let has_door = record::panel(&record::document(host)?)?["has_door"] == true;
    let missing: Vec<Role> = l.missing().filter(|r| *r != Role::Door || has_door).collect();
    if missing.is_empty() {
        return measure(host, &l, String::new());
    }
    let verb = if missing.len() == 1 { "is" } else { "are" };
    let names = missing.iter().map(|r| r.name().to_lowercase()).collect::<Vec<_>>().join(" and the ");
    let missing: Vec<&str> = missing.into_iter().map(Role::word).collect();
    // With no window there is no form and SolidCraft ends the run here, in words of its own to which it adds this.
    host.note(&format!(
        "the {} {verb} not assigned: assign what there is, or call `{ASKING}` with a body of each as `[{{\"type\": \"body\", \"name\": \"…\"}}]`; one left out is done without",
        missing.join(" and the ")
    ));
    host.open_form(ASKING, &json!({}))?;
    Ok(json!({
        "missing": missing, "changed": false,
        "message": format!("Nothing was located yet: the {names} {verb} not assigned. Pick what the form asks for and press Run. Leave empty what the cabinet has not got."),
    }))
}

/// `auto-locate-with`: assign the enclosure, the door and the plate picked, then measure where everything assigned stands.
///
/// # Errors
/// `invalid-input` for a pick that is no such part; as [`measure`].
pub(crate) fn auto_locate_with(host: &mut dyn Host, params: &Value) -> Result<Value, Error> {
    let mut l = links::links(host)?;
    let mut words = String::new();
    for role in Role::CABINET {
        let field = role.word();
        let picked = &params[field][0];
        let Some(body) = picked["body"].as_str().or(picked["name"].as_str()) else { continue };
        if !l.missing().any(|r| r == role) {
            return Err(Error::invalid(field, format!("the {} is assigned already", role.name().to_lowercase())));
        }
        let design = design::read(host, &l.enclosure, &l.locations)?;
        let found = design.bodies.iter().find(|b| b.counted.name == body);
        let found = found.ok_or_else(|| Error::invalid(field, format!("there is no body `{body}` in the design")))?;
        let loose = "it is in no component: right-click it, make a component of it (Create Components from Bodies), and pick again";
        let part = l.placed_at(&found.path).ok_or_else(|| Error::invalid(field, format!("`{body}`: {loose}")))?;
        let chosen = links::stands_for(&l, part, false).map_err(|_| Error::invalid(field, format!("`{body}`: {loose}")))?;
        words.push_str(&links::assign_cabinet(host, &l, role, chosen)?);
        words.push(' ');
        l = links::links(host)?;
    }
    measure(host, &l, words)
}

/// What was measured, by name.
#[derive(Default)]
struct Measured {
    /// Each device, each fitted plate and each component located.
    devices: Vec<(String, Side)>,
    plates: Vec<(String, Side)>,
    runs: Vec<(String, Side)>,
    by_hand: Vec<String>,
    /// At no face, with the location kept.
    nowhere: Vec<String>,
    /// Components with pieces at different faces.
    apart: Vec<String>,
}

/// Where the part whose box is the first stands. The second are the faces that say on which one it is when it is at several.
type Stands<'a> = dyn Fn(&Block, &[Side]) -> Option<Side> + 'a;

/// Locate the fitted plates of the record in `document`, which is changed.
fn plates(l: &Links, document: &mut Value, design: &Design, stands: &Stands, found: &mut Measured) {
    for p in record::fitted_plates(&document["panel"].clone()) {
        let Some(id) = p["id"].as_str() else { continue };
        let mut of = design.built.iter().filter(|c| c.role == Role::FittedPlate && c.device.as_deref() == Some(id));
        let Some(block) = of.next().filter(|_| of.next().is_none()).and_then(design::Built::block) else { continue };
        let name = l.name_of(Some(id)).unwrap_or(id).to_string();
        locate(l, document, id, name, stands(&block, &l.locations.deciding(id)), found, |found| &mut found.plates);
    }
}

/// Keep the face `stands` as the location of the device or the fitted plate `id`, unless a person set that.
fn locate(
    l: &Links, document: &mut Value, id: &str, name: String, stands: Option<Side>, found: &mut Measured,
    list: fn(&mut Measured) -> &mut Vec<(String, Side)>,
) {
    let now = l.locations.at(id);
    if now.is_by_hand {
        found.by_hand.push(name);
    } else if let Some(side) = stands {
        location::set(document, id, Location { side, is_by_hand: false });
        list(found).push((name, side));
    } else {
        found.nowhere.push(format!("{name} ({})", location::name(now.side)));
    }
}

/// Locate the devices of the record in `document`, which is changed.
fn devices(l: &Links, document: &mut Value, design: &Design, stands: &Stands, found: &mut Measured) {
    for s in stood::stand(&document["panel"].clone(), &design.built) {
        let Some(block) = s.component.ok().and_then(|i| design.built.get(i)?.block()) else { continue };
        // A part of a device the export does not hold has no location.
        if l.name_of(Some(&s.id)).is_none() {
            continue;
        }
        locate(l, document, &s.id, s.name, stands(&block, &l.locations.deciding(&s.id)), found, |found| &mut found.devices);
    }
}

/// Locate the components of rails and trunking.
fn components(host: &mut dyn Host, l: &Links, design: &Design, stands: &Stands, found: &mut Measured) -> Result<bool, Error> {
    let runs = rails::runs_in(&l.enclosure, &design.built);
    let mut is_changed = false;
    for p in Role::RUNS.into_iter().flat_map(|role| l.runs_of(role)) {
        let name = format!("`{}`", p.name);
        if p.location.is_by_hand {
            found.by_hand.push(name);
            continue;
        }
        let own = runs.iter().filter(|r| l.placed_at(&r.assigned).is_some_and(|q| q.id == p.id));
        let sides: Vec<Option<Side>> = own.map(|r| stands(&r.block, &[p.location.side])).collect();
        match sides.as_slice() {
            [] => {}
            [first, rest @ ..] if rest.iter().any(|s| s != first) => found.apart.push(name),
            [None, ..] => found.nowhere.push(format!("{name} ({})", location::name(p.location.side))),
            [Some(side), ..] => {
                if p.location.side != *side {
                    keep_on(host, p, Location { side: *side, is_by_hand: false })?;
                    is_changed = true;
                }
                found.runs.push((name, *side));
            }
        }
    }
    Ok(is_changed)
}

/// Measure where everything assigned stands and keep that as its location, after `done`, what the run did before.
///
/// # Errors
/// Whatever a command refuses.
fn measure(host: &mut dyn Host, l: &Links, done: String) -> Result<Value, Error> {
    let design = design::read(host, &l.enclosure, &l.locations)?;
    if let Some(why) = front::misfit(&design.built) {
        let words = format!("{done}Nothing was located: {why}. Then press Auto locate again.");
        return Ok(json!({"changed": !done.is_empty(), "message": words}));
    }
    let sheets = Sheets::of(&design.built);
    // A door that cannot be told how it stands is one that nothing is found on, which is said.
    let open = match export::open_door(host, &design) {
        Err(Error::Unsupported(_)) => None,
        other => other?,
    };
    let on_open = |b: &Block| open.as_ref().and_then(|open| open.carries(b));
    let stands = |b: &Block, deciding: &[Side]| on_open(b).or_else(|| standing::side_of(b, deciding, &sheets));
    let plate_stands = |b: &Block, deciding: &[Side]| on_open(b).or_else(|| standing::side_of_plate(b, deciding, &sheets));
    let mut document = record::document(host)?;
    let before = document.clone();
    let mut found = Measured::default();
    devices(l, &mut document, &design, &stands, &mut found);
    plates(l, &mut document, &design, &plate_stands, &mut found);
    let is_new = document != before;
    if is_new {
        host.run("storage.set", &json!({"document": document}))?;
    }
    let is_moved = components(host, l, &design, &stands, &mut found)?;

    let mut words = vec![done.trim_end().to_string()];
    let each = |of: &[(String, Side)], side: Side| of.iter().filter(|(_, s)| *s == side).count();
    let sides: Vec<String> =
        Side::ALL.into_iter().filter(|s| each(&found.devices, *s) > 0).map(|s| format!("{} {}", each(&found.devices, s), location::on(s))).collect();
    let n = found.devices.len();
    words.push(if n == 0 { "No device was located.".into() } else { format!("Located {}: {}.", count(n, "device", "devices"), sides.join(", ")) });
    for (what, of) in [("Fitted plates", &found.plates), ("Rails and trunking", &found.runs)] {
        if !of.is_empty() {
            let all: Vec<String> = of.iter().map(|(name, side)| format!("{name} {}", location::on(*side))).collect();
            words.push(format!("{what}: {}.", all.join(", ")));
        }
    }
    for (what, names) in [
        ("Set by hand and left as they are", &mut found.by_hand),
        ("At no face, so left as they were", &mut found.nowhere),
        ("With pieces at different faces, so left as they were: make a component of each", &mut found.apart),
    ] {
        names.sort_by(|a, b| links::in_order(a, b));
        if !names.is_empty() {
            words.push(format!("{what}: {}.", links::some_of(names.iter().map(String::as_str), links::MAX_REPORTED)));
        }
    }
    let missing: BTreeSet<&str> = l.missing().map(Role::word).collect();
    for (role, why) in [(Role::Enclosure, "nothing was found on its walls"), (Role::Plate, "nothing was found on it")] {
        if missing.contains(role.word()) {
            words.push(format!("The {} is not assigned, so {why}.", role.name().to_lowercase()));
        }
    }
    if open.is_none()
        && let Sheet::Unknown(why) = &sheets.door
    {
        words.push(format!("Nothing was looked for on the door, as {why}: shut it and press Auto locate again."));
    }
    let located = |of: &[(String, Side)]| -> Vec<Value> { of.iter().map(|(name, side)| json!({"name": name, "located": side.word()})).collect() };
    Ok(json!({
        "devices": located(&found.devices), "fitted_plates": located(&found.plates), "by_hand": found.by_hand, "at_no_face": found.nowhere, "pieces_apart": found.apart,
        "changed": is_new || is_moved || !done.is_empty(),
        "message": words.into_iter().filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" "),
    }))
}
