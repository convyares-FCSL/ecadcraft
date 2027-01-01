//! What follows one edit, through the app's project on a copy of a written file, with the Checks list kept (as when it is
//! shown): the time of the command, and of the catch-up after it ([`ecad_engine::Project::catch_up`]), which the window
//! waits for in the frame after the edit.
//!
//! # Semantics
//! - **value**: `setprop heat loss` on a device that is there, a load where the project has one.
//! - **symbol**: a lamp placed on a free place of the first page.
//! - **channel**: the text of one PLC channel. The copy gains the nodes and slots of [`crate::plc`] for it.
//! - Each is given [`TIMES`] times: the median. What takes it back is not timed.

use std::path::Path;
use std::time::Instant;

use ecad_canvas::Session;
use ecad_engine::ProjectHandle;
use serde_json::{Value, json};

use crate::measure::{copied, median, ms, path_text};

const OPEN_SEED: u64 = 0x0072_0000;
/// How many times each edit is given.
const TIMES: usize = 10;

/// The command and the catch-up after it, in ms.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Followed {
    pub command: f64,
    pub catch_up: f64,
}

/// What [`measure`] measured.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct MeasuredFollow {
    pub value: Followed,
    pub symbol: Followed,
    pub channel: Followed,
}

fn caught_up(project: &ProjectHandle, s: &mut Session) -> Result<(), String> {
    project.configure(s, |p| p.catch_up()).map_err(|e| e.to_string())
}

/// Give `command` [`TIMES`] times with what `params` makes of the number of the time, each taken back after it.
fn given(project: &ProjectHandle, s: &mut Session, command: &str, params: impl Fn(usize) -> Value) -> Result<Followed, String> {
    let (mut commands, mut followed) = (Vec::new(), Vec::new());
    for i in 0..TIMES {
        let t = Instant::now();
        s.execute(command, &params(i)).map_err(|e| format!("{command}: {e}"))?;
        commands.push(ms(t));
        let t = Instant::now();
        caught_up(project, s)?;
        followed.push(ms(t));
        s.execute("undo", &json!({})).map_err(|e| format!("undo: {e}"))?;
        caught_up(project, s)?;
    }
    Ok(Followed { command: median(&mut commands), catch_up: median(&mut followed) })
}

/// Measure what follows an edit on a copy of `path`.
///
/// # Errors
/// A copy cannot be made or opened, or a command fails.
pub fn measure(path: &Path, scratch: &Path) -> Result<MeasuredFollow, String> {
    ecad_engine::install();
    let copy = copied(path, scratch, "follow.ecadproj")?;
    let mut s = Session::empty();
    let (project, _) =
        ProjectHandle::open_file_in(&mut s, path_text(&copy)?, OPEN_SEED, ecad_engine::cables::views::Settings::none()).map_err(|e| e.to_string())?;
    crate::plc::populate(&project, &mut s)?;
    let (page, device, slot) = project
        .configure(&mut s, |p| {
            let doc = p.ledger.document();
            let load = doc.devices().keys().copied().find(|c| ecad_electrical::circuits::load_tree::is_load(doc, *c));
            let found = (doc.page_order().first().copied(), load.or_else(|| doc.devices().keys().next().copied()), first_slot(p.derived().plc(doc)));
            p.checks();
            found
        })
        .map_err(|e| e.to_string())?;
    let (page, device, slot) = (page.ok_or("no page")?, device.ok_or("no device")?.hex(), slot.ok_or("no slot")?.hex());
    project.open_page(&mut s, page).map_err(|e| e.to_string())?;
    caught_up(&project, &mut s)?;
    let out = MeasuredFollow {
        value: given(&project, &mut s, "setprop", |i| json!({"device": device, "key": "heat_loss", "value": format!("{}", 20 + i)}))?,
        symbol: given(&project, &mut s, "place", |_| json!({"symbol": "lamp", "at": [600, 60]}))?,
        channel: given(&project, &mut s, "plcchannel", |i| json!({"slot": slot, "channel": 0, "text": format!("Bench {i}")}))?,
    };
    drop(project);
    crate::measure::release_lock_file(&copy);
    Ok(out)
}

/// The first I/O slot [`crate::plc::populate`] added.
fn first_slot(plc: &ecad_electrical::plc::kept::Plc) -> Option<ecad_model::DeviceId> {
    let node = plc.nodes_by_tag().first()?.id;
    plc.slots_of(node).into_iter().find(|c| c.slot_number == Some(1)).map(|c| c.id)
}
