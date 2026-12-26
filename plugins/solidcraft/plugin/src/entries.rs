//! The entry `import`, run against any [`Host`], and what the other entries share with it.
//!
//! # Semantics
//! - It reads one panel exchange file from the approved folder: the one named, or with no name the newest in the list ECADCraft
//!   keeps there (`waiting`), and puts what it says into the design's own data (`record`). It draws nothing, assigns nothing and
//!   changes no part, in a design that holds the panel already as in one that does not. One run is one undo step.
//! - `import-refresh` is the person's button, which asks nothing. In a design that holds a panel it imports that panel's own file again, and
//!   the list is read again from 3D whether or not that file is there. In one that holds none it imports the panel clicked in the list, or
//!   the only one waiting, and else lists those waiting.
//! - One design holds one panel: another is refused.
//! - A file the approved folder refuses is reported with the approval it needs and how to do without it. One that is not there is
//!   named with the folder looked in.
//!
//! Excludes: which part is which device (`links`) and how the panel goes back to ECAD (`export`).

use std::collections::BTreeMap;

use serde_json::{Value, json};

use crate::exchange::{self, Exchange};
use crate::record::{self, Held};
use crate::waiting::{self, EXPORT, Place, REINSTALL, approved_folder, project_word};
use crate::{Error, Host, links, pick};

/// The folder grant the plugin reads exchange files from and writes the panel drawing file to.
pub const GRANT: &str = "panel";
/// Most commands one run makes, so a design of any size ends in good time. SolidCraft's own limit is far above it, as an
/// entry that makes many is a long job.
pub const MAX_COMMANDS: usize = 4000;
/// Largest reply one run may give back: SolidCraft's limit on a plugin's result.
pub const MAX_REPLY_BYTES: usize = 1024 * 1024;
/// The plugin's name and version, as the panel drawing file's `made_by` gives it.
pub const MADE_BY: &str = concat!("SolidCraft with ECAD panel plugin ", env!("CARGO_PKG_VERSION"));
/// Most names one part of a message lists.
const NAMED: usize = 12;

/// `n` and the noun, singular or plural.
pub(crate) fn count(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// A refused file, with which approval it needs and, when there is a way, how to do without one.
pub(crate) fn granted<T>(r: Result<T, Error>, without: Option<&str>) -> Result<T, Error> {
    let or = without.map(|w| format!(". Or {w}")).unwrap_or_default();
    r.map_err(|e| match e {
        Error::Permission(s) => Error::Permission(format!(
            "{s}: the folder `{GRANT}` has to be approved, and be the one ECADCraft shows under Panels > 3D (open that card if the folder was deleted: it is made again). To approve it, {REINSTALL}{or}"
        )),
        other => other,
    })
}

/// The panel exchange file `name` in the approved folder, with no name the newest in its list, and its place there.
fn file_in_folder(host: &mut dyn Host, name: Option<&str>) -> Result<(Exchange, Option<Place>), Error> {
    let name = match name {
        Some(name) => name.replace('\\', "/"),
        None => {
            let newest = waiting::panels(host)?.map(|p| p.into_iter().next().map(|p| p.file).unwrap_or_default());
            newest.map_err(|none| Error::invalid("file", none.why))?
        }
    };
    let reason = match host.read_file(GRANT, &name) {
        Err(Error::Invalid { reason, .. }) => reason,
        read => {
            let bytes = granted(read, Some("give the exchange file's content to the entry `import-text` as `exchange`"))?;
            return Ok((exchange::read(&bytes)?, Some(Place::of(&name))));
        }
    };
    let gone = format!("`{name}` could not be read: {reason}");
    // Asking for the folder ends the run when the `file` commands are not approved, and then this is what says why.
    host.note(&gone);
    let folder = approved_folder(host);
    Err(Error::invalid(
        "file",
        format!(
            "{gone}. The plugin looked in {folder}, which must be the folder ECADCraft shows under Panels > 3D. If it is, press Export for 3D there. If it is not: {REINSTALL}"
        ),
    ))
}

/// The exchange named by `import`'s parameters: `exchange` (its JSON, as text or as an object) or `file` (a
/// path in the approved folder; the newest waiting with neither), and the place of a file.
fn source(host: &mut dyn Host, params: &Value) -> Result<(Exchange, Option<Place>), Error> {
    match (params.get("exchange").filter(|v| !v.is_null()), params.get("file").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty())) {
        (Some(_), Some(_)) => Err(Error::invalid("file", "give the exchange file's text or its file name, not both")),
        (Some(Value::String(text)), None) => Ok((exchange::read(text.as_bytes())?, None)),
        (Some(v @ Value::Object(_)), None) => Ok((exchange::read(v.to_string().as_bytes())?, None)),
        (Some(_), None) => Err(Error::invalid("exchange", "the panel exchange file's JSON, as text or as an object")),
        (None, name) => file_in_folder(host, name),
    }
}

/// `import-refresh`: bring the panel this design holds up to date from ECADCraft's export, if that is there and newer, and have the list read
/// again; in a design that holds none, import the panel clicked, or the only one waiting.
///
/// # Errors
/// `unsupported` for an older record; as [`import`] in a design that holds no panel.
pub(crate) fn import_or_refresh(host: &mut dyn Host) -> Result<Value, Error> {
    match record::held(&record::document(host)?) {
        Held::Panel(panel) => refreshed(host, &panel),
        Held::Older => Err(Error::Unsupported(record::OLDER.into())),
        Held::Nothing => {
            let clicked = pick::kept(host)?.pick.and_then(|p| waiting::file_of(&p.row).map(str::to_string));
            let waits = waiting::panels(host)?.unwrap_or_default();
            let only = if let [one] = waits.as_slice() { Some(&one.file) } else { None };
            match clicked.as_ref().filter(|file| waits.iter().any(|w| w.file == **file)).or(only) {
                Some(file) => import(host, &json!({"file": file})),
                None => waiting::show(host),
            }
        }
    }
}

/// Bring `panel`, which this design holds, up to date. An export that cannot be had is said and stops nothing: the list is read again all the
/// same, as it is after every run with a message.
fn refreshed(host: &mut dyn Host, panel: &Value) -> Result<Value, Error> {
    let at = panel["location"].as_str().unwrap_or("?");
    let Some(place) = Place::kept(&panel["place"]) else {
        let words = format!("The list was read again. Panel {at} was imported as text, so there is no export of it to look for.");
        return Ok(json!({"changed": false, "status": "List read again", "message": words}));
    };
    let file = place.file(EXPORT);
    let read = host.read_file(GRANT, &file).and_then(|bytes| exchange::read(&bytes));
    let why = match read {
        Ok(x) => return bring_in(host, &x, Some(place)),
        Err(e @ (Error::Cancelled | Error::Limit(_))) => return Err(e),
        Err(e) => e,
    };
    let words = format!(
        "The list was read again, but the export of panel {at} was not found: `{file}` could not be read ({why}). Press Export for 3D in ECADCraft; if that does not help, the folder approved here is not the one ECADCraft shows under Panels > 3D."
    );
    Ok(json!({"changed": false, "status": "Export not found", "message": words}))
}

/// Each device of the record `panel` by its id, with what the person calls it.
fn names(panel: &Value) -> BTreeMap<&str, &str> {
    record::devices(panel).filter_map(|d| d["id"].as_str().map(|id| (id, d["tag"].as_str().unwrap_or(id)))).collect()
}

fn some_of(names: &[String]) -> String {
    let shown = names.iter().take(NAMED).map(String::as_str).collect::<Vec<_>>().join(", ");
    if names.len() > NAMED { format!("{shown} and {} more", names.len() - NAMED) } else { shown }
}

/// `import`: bring the panel of one exchange file into the design's data, for the first time or again.
///
/// # Errors
/// `invalid-input` for a missing or broken file; as [`bring_in`].
pub(crate) fn import(host: &mut dyn Host, params: &Value) -> Result<Value, Error> {
    let (x, place) = source(host, params)?;
    bring_in(host, &x, place)
}

/// Put what the export `x` says into the design's data.
///
/// # Errors
/// `unsupported` for a design that holds another panel or an older record; whatever a command refuses.
fn bring_in(host: &mut dyn Host, x: &Exchange, place: Option<Place>) -> Result<Value, Error> {
    let mut document = record::document(host)?;
    let before = match record::held(&document) {
        Held::Nothing => None,
        Held::Older => return Err(Error::Unsupported(record::OLDER.into())),
        Held::Panel(p) => Some(p),
    };
    if let Some(b) = before.as_ref().filter(|b| b["project"] != x.project.id.as_str() || b["enclosure"] != x.enclosure.id.as_str()) {
        return Err(Error::Unsupported(format!(
            "this design holds panel {} of ECAD, and this export is of another panel, {}: import it into the design of that cabinet, or into a new design",
            b["location"].as_str().unwrap_or("?"),
            x.location_name()
        )));
    }
    let panel = record::of(x, place.as_ref(), before.as_ref());
    let (mut new, mut gone, mut retagged) = (Vec::new(), Vec::new(), Vec::new());
    if let Some(b) = &before {
        let (had, has) = (names(b), names(&panel));
        for (id, name) in &has {
            match had.get(id) {
                None => new.push((*name).to_string()),
                Some(old) if old != name => retagged.push(format!("{old} is {name}")),
                Some(_) => {}
            }
        }
        gone.extend(had.iter().filter(|(id, _)| !has.contains_key(*id)).map(|(_, name)| (*name).to_string()));
        for list in [&mut new, &mut gone, &mut retagged] {
            list.sort_by(|a, b| links::in_order(a, b));
        }
    }
    let changed = before.as_ref() != Some(&panel);
    if changed {
        document["panel"] = panel;
        host.run("storage.set", &json!({"document": document}))?;
    }
    let (at, devices) = (x.location_name(), count(x.devices.len(), "device", "devices"));
    let mut words = match &before {
        None => format!(
            "Imported panel {at} of project {} with {devices}. Nothing was drawn. For each part: select it in 3D, click what it is in the list, press Assign/Unassign.",
            project_word(x.project.name.as_deref())
        ),
        Some(_) if !changed => format!("Panel {at} is up to date: ECADCraft has nothing new."),
        Some(_) => format!("Panel {at} is brought up to date, with {devices}. Nothing in 3D was changed."),
    };
    let status = match &before {
        None => format!("{at} imported"),
        Some(_) if !changed => "Nothing new".to_string(),
        Some(_) => "Brought up to date".to_string(),
    };
    for (what, which) in [("New in ECADCraft", &new), ("No longer in ECADCraft", &gone), ("Another tag", &retagged)] {
        if !which.is_empty() {
            words.push_str(&format!(" {what}: {}.", some_of(which)));
        }
    }
    Ok(json!({
        "project": x.project.name,
        "enclosure": at,
        "file": place.map(|p| p.file(EXPORT)),
        "fingerprint": x.fingerprint,
        "devices": x.devices.len(),
        "updated": before.is_some(),
        "changed": changed,
        "new": new,
        "gone_from_ecad": gone,
        "retagged": retagged,
        "status": status,
        "message": words,
    }))
}
