//! The same work done in CADCraft's session and in ours, step by step.

use cadcraft_engine as cad;
use cadcraft_engine::snap::tracking;
use serde_json::{Value, json};

use super::{common, drawing, kind, old, old_geom, v2};
use crate::own::compare::Lost;
use crate::own::doc::{Entity, Handle};
use crate::own::geom::Vec2;
use crate::own::session::{Input, Session, View, parse_point};
use crate::own::snap::tracking::{Taken, Track};

/// Whether two values are the same, numbers to nine places.
fn alike(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(a), Value::Number(b)) => {
            let (a, b) = (a.as_f64().unwrap_or(f64::NAN), b.as_f64().unwrap_or(f64::NAN));
            (a - b).abs() <= 1e-9 * a.abs().max(b.abs()).max(1.0)
        }
        (Value::Array(a), Value::Array(b)) => a.len() == b.len() && a.iter().zip(b).all(|(a, b)| alike(a, b)),
        (Value::Object(a), Value::Object(b)) => a.len() == b.len() && a.iter().all(|(k, v)| b.get(k).is_some_and(|w| alike(v, w))),
        _ => a == b,
    }
}

fn shape(e: &old::Entity) -> Option<Entity> {
    let mut lost = Lost(Vec::new());
    Some(Entity { handle: Handle(e.handle.0), common: common(&e.common, &mut lost), kind: kind(&e.kind, &mut lost)? })
}

/// What a drawing has besides its shapes: names only, but for the blocks.
fn tables(d: &crate::own::doc::Drawing) -> Value {
    let names = |of: Vec<&String>| json!(of);
    let blocks: Vec<_> = d.blocks.iter().map(|(name, b)| json!([name, b.entities.iter().collect::<Vec<_>>()])).collect();
    json!({
        "layers": names(d.layers.iter().map(|l| &l.name).collect()),
        "line types": names(d.linetypes.iter().map(|l| &l.name).collect()),
        "styles": names(d.text_styles.iter().map(|t| &t.name).collect()),
        "blocks": blocks,
    })
}

/// What can be seen of CADCraft's session, `since` that much was said.
fn seen_there(s: &cad::Session, since: u64) -> Vec<(&'static str, Value)> {
    let mut out = vec![
        ("prompt", json!(s.current_prompt().map(|p| p.display()))),
        ("selection", json!(s.selection().iter().map(|h| h.0).collect::<Vec<_>>())),
        ("window", json!(s.pending_window.map(|w| v2(w.corner)))),
        ("said", json!(s.log_since(since))),
        ("band", json!(s.preview(s.cursor).iter().filter_map(shape).collect::<Vec<_>>())),
        ("value", json!(s.live_value(s.cursor))),
        ("last point", json!(v2(s.last_point))),
    ];
    if let Ok(st) = s.state() {
        let view = st.view();
        out.push(("view", json!({ "center": v2(view.center), "height": view.height, "earlier": st.view_history.len() })));
        let names = |steps: &[cad::Snapshot]| json!(steps.iter().map(|u| &u.label).collect::<Vec<_>>());
        out.push(("shapes", json!(drawing(&st.doc).0.model.iter().collect::<Vec<_>>())));
        let page = drawing(&st.doc).0;
        out.push(("groups", json!(page.groups)));
        out.push(("tables", tables(&page)));
        out.push(("undo", names(&st.undo)));
        out.push(("redo", names(&st.redo)));
        out.push(("previous", json!(st.previous_selection.iter().map(|h| h.0).collect::<Vec<_>>())));
    }
    out
}

/// The same of ours.
fn seen_here(s: &Session, since: u64) -> Vec<(&'static str, Value)> {
    let mut out = vec![
        ("prompt", json!(s.current_prompt().map(|p| p.display()))),
        ("selection", json!(s.selection())),
        ("window", json!(s.pending_window.map(|w| w.corner))),
        ("said", json!(s.log_since(since))),
        ("band", json!(s.preview(s.cursor))),
        ("value", json!(s.live_value(s.cursor))),
        ("last point", json!(s.last_point)),
    ];
    if let Ok(st) = s.state() {
        let view = st.view();
        out.push(("view", json!({ "center": view.center, "height": view.height, "earlier": st.view_history.len() })));
        let names = |steps: &[crate::own::session::Snapshot]| json!(steps.iter().map(|u| &u.label).collect::<Vec<_>>());
        out.push(("shapes", json!(st.doc.model.iter().collect::<Vec<_>>())));
        out.push(("groups", json!(st.doc.groups)));
        out.push(("tables", tables(&st.doc)));
        out.push(("undo", names(&st.undo)));
        out.push(("redo", names(&st.redo)));
        out.push(("previous", json!(st.previous_selection)));
    }
    out
}

/// Of two lists, what only one of them has; of anything else, all of it.
fn only_in(a: &Value, b: &Value) -> Value {
    let (Value::Array(of), Value::Array(other)) = (a, b) else { return a.clone() };
    if of.iter().all(|x| other.iter().any(|y| alike(x, y))) {
        return a.clone();
    }
    of.iter().filter(|x| !other.iter().any(|y| alike(x, y))).cloned().collect()
}

fn answer<E: std::fmt::Display>(r: Result<Value, E>) -> Value {
    r.unwrap_or_else(|e| json!({ "error": e.to_string() }))
}

/// Of an answer of theirs what ours tells too: ours says less of some things.
fn told(theirs: &Value, ours: &Value) -> Value {
    match (theirs, ours) {
        (Value::Object(a), Value::Object(b)) => {
            a.iter().filter_map(|(k, v)| Some((k.clone(), told(v, b.get(k)?)))).collect::<serde_json::Map<_, _>>().into()
        }
        (Value::Array(a), Value::Array(b)) if a.len() == b.len() => a.iter().zip(b).map(|(a, b)| told(a, b)).collect(),
        _ => theirs.clone(),
    }
}

/// What a track is, by CADCraft's names of its parts.
fn track_there(t: &tracking::Track) -> Value {
    let paths: Vec<_> = t.paths.iter().map(|p| json!([format!("{:?}", p.kind), p.name, v2(p.from)])).collect();
    json!([paths, t.object])
}

/// The cursor moved to `q` in both `seconds` after the last move, as CADCraft's window does it and as ours does.
fn hover(theirs: &mut cad::Session, ours: &mut Session, q: old_geom::Vec2, clock: &mut f64, seconds: f64) -> (Value, Value) {
    *clock += seconds;
    let prompt = theirs.current_prompt();
    let (mut to, mut snapped, mut there) = (q, None, Value::Null);
    let aperture = ours.pixel_size() * ours.settings.aperture;
    match prompt.filter(cad::pointmod::accepts) {
        Some(p) if theirs.pending_window.is_none() => {
            let tol = ours.pixel_size() * 6.0;
            let query = tracking::CursorQuery { base: p.base, deferred: p.deferred, corner: p.corner, aperture, tol, now: *clock, shift: false };
            let r = theirs.snap_cursor(q, &query);
            (to, snapped) = (r.point, r.snap);
            there = json!([r.track.as_ref().map(track_there), r.wait]);
            if let Some(only) = theirs.snap_override() {
                let hit = theirs.doc().ok().and_then(|d| cad::snap::osnap(d, &old::Space::Model, q, aperture, only, p.base, p.deferred));
                to = hit.map_or(if snapped.is_some() { q } else { to }, |h| h.point);
                snapped = hit;
            }
        }
        Some(_) => {}
        None => theirs.tracking.clear(),
    }
    (theirs.cursor, theirs.cursor_deferred) = (to, snapped.and_then(|h| h.deferred));
    let own = ours.move_cursor(v2(q), *clock, false);
    let paths = |t: &Track| json!(t.paths.iter().map(|p| json!([format!("{:?}", p.kind), p.name, p.from])).collect::<Vec<_>>());
    let here = own.track.as_ref().map(|t| json!([paths(t), t.crossing]));
    let here = if there.is_null() { Value::Null } else { json!([here, own.wait]) };
    let taken: Vec<_> = theirs.tracking.acquired.iter().map(|t| v2(t.at())).collect();
    let own_taken: Vec<_> = ours.tracker.taken.iter().map(Taken::at).collect();
    (json!([v2(to), snapped.map(|h| h.name), there, taken]), json!([own.point, own.snap.map(|h| h.name), here, own_taken]))
}

/// One step of the work, in both.
fn step(theirs: &mut cad::Session, ours: &mut Session, line: &str, clock: &mut f64) -> (Value, Value) {
    let (verb, rest) = line.split_once(' ').unwrap_or((line, ""));
    let p = parse_point(rest, Vec2::ZERO).unwrap_or(Vec2::ZERO);
    let q = old_geom::Vec2::new(p.x, p.y);
    let (a, b) = match verb {
        ":click" | ":shift" => {
            (theirs.cursor, ours.cursor) = (q, p);
            if ours.running.is_some() {
                (theirs.input(cad::Input::Point(q)), ours.input(Input::Point(p)))
            } else {
                (theirs.idle_click(q, verb == ":shift"), ours.idle_click(p, verb == ":shift"))
            }
        }
        ":at" => {
            (theirs.cursor, ours.cursor) = (q, p);
            (Ok(()), Ok(()))
        }
        ":over" => return hover(theirs, ours, q, clock, 0.1),
        ":rest" => {
            hover(theirs, ours, q, clock, 0.1);
            return hover(theirs, ours, q, clock, 1.0);
        }
        ":pick" => {
            // A click where the snaps put the cursor.
            let (a, b) = hover(theirs, ours, q, clock, 0.1);
            let place = |v: &Value| json!([v.get(0), v.get(1)]);
            if !alike(&place(&a), &place(&b)) {
                return (a, b);
            }
            let there = theirs.cursor_deferred.map_or(cad::Input::Point(theirs.cursor), cad::Input::Deferred);
            (theirs.input(there), ours.input(ours.cursor_deferred.map_or(Input::Point(ours.cursor), Input::Deferred)))
        }
        ":set" => {
            // `osmode`, `polar` (degrees, 0 is off), `otrack` or `snap` (0 or 1), and its value.
            let (what, value) = rest.split_once(' ').unwrap_or((rest, "0"));
            let value: u32 = value.parse().unwrap_or(0);
            match what {
                "osmode" => (theirs.settings.osmode, ours.settings.osmode) = (value, value),
                "otrack" => (theirs.settings.otrack, ours.settings.otrack) = (value > 0, value > 0),
                "snap" => (theirs.settings.snapmode, ours.settings.snapmode) = (value > 0, value > 0),
                _ => {
                    let step = crate::own::session::from_degrees(f64::from(value));
                    (theirs.settings.polarmode, ours.settings.polarmode) = (value > 0, value > 0);
                    (theirs.settings.polarang, ours.settings.polarang) = (step, step);
                }
            }
            (Ok(()), Ok(()))
        }
        ":drag" => {
            let (a, b) = (theirs.begin_window(q), ours.begin_window(p));
            return (json!(a), json!(b));
        }
        ":esc" => {
            theirs.cancel();
            ours.cancel();
            (Ok(()), Ok(()))
        }
        ":new" => {
            // Both show an empty page as ours opens.
            let (mut page, open) = (old::Drawing::new_metric(), View::default());
            page.header.set_saved_view(old_geom::Vec2::new(open.center.x, open.center.y), open.height);
            ours.open_drawing(drawing(&page).0, "new", None);
            theirs.open_drawing(page, "new", None);
            (Ok(()), Ok(()))
        }
        ":ortho" => {
            theirs.settings.orthomode = rest == "on";
            ours.settings.orthomode = rest == "on";
            (Ok(()), Ok(()))
        }
        ":read" => {
            let (id, params) = rest.split_once(' ').unwrap_or((rest, "{}"));
            let params = serde_json::from_str(params).unwrap_or(Value::Null);
            let (a, b) = (answer(theirs.execute(id, &params)), answer(ours.execute(id, &params)));
            return (told(&a, &b), b);
        }
        ":run" => {
            let (id, params) = rest.split_once(' ').unwrap_or((rest, "{}"));
            let params = serde_json::from_str(params).unwrap_or(Value::Null);
            return (answer(theirs.execute(id, &params)), answer(ours.execute(id, &params)));
        }
        _ => (theirs.cmdline(line), ours.cmdline(line)),
    };
    (answer(a.map(|()| Value::Null)), answer(b.map(|()| Value::Null)))
}

/// Does `work` on `d` in both sessions and gives every difference after each step, up to the step after which they are no
/// longer in the same place. A line of the work is typed, but for these: `:click x,y`, `:shift x,y` (a click with Shift),
/// `:at x,y` (the cursor goes there), `:over x,y` (it moves there and snaps), `:rest x,y` (and stays), `:pick x,y` (and a
/// click there), `:set osmode 33` (a setting), `:drag x,y` (press and drag), `:esc`, `:ortho on` or `off`, `:new` (another drawing in
/// front), `:run command {json}`, `:read command {json}` (only what ours tells is compared), and `:differs band`: from there on that is not compared.
/// What stands after ` # ` says which difference is meant to be, by what is seen: `said`, `band` and so on. `fails` says that
/// both refuse the step; one that is refused without it ends the work, since what follows would not be what it says.
pub fn session_differences(d: &old::Drawing, work: &str) -> Vec<String> {
    let mut theirs = cad::Session::empty();
    theirs.open_drawing(d.clone(), "page", None);
    let mut ours = Session::empty();
    ours.open_drawing(drawing(d).0, "page", None);
    let mut out = Vec::new();
    let mut always = Vec::new();
    let mut clock = 0.0;
    for (i, line) in work.lines().enumerate().filter(|(_, l)| !l.trim_start().starts_with("//")) {
        let (line, meant) = line.split_once(" # ").unwrap_or((line, ""));
        let line = line.trim_start();
        if let Some(what) = line.strip_prefix(":differs ") {
            always.push(what);
            continue;
        }
        let since = (theirs.log_mark(), ours.log_mark());
        let (a, b) = step(&mut theirs, &mut ours, line, &mut clock);
        if a.get("error").is_some() != meant.contains("fails") {
            out.push(format!("step {} `{line}` answered {a}: the work says otherwise", i + 1));
            break;
        }
        let mut there = seen_there(&theirs, since.0);
        let mut here = seen_here(&ours, since.1);
        there.push(("answer", a));
        here.push(("answer", b));
        let before = out.len();
        for ((what, a), (_, b)) in there.iter().zip(&here) {
            if !alike(a, b) && !meant.split(", ").chain(always.iter().copied()).any(|m| m == *what) {
                out.push(format!("step {} `{line}`, {what}: CADCraft {}, ours {}", i + 1, only_in(a, b), only_in(b, a)));
            }
        }
        if out.len() > before && out.iter().skip(before).any(|d| [", prompt:", ", shapes:", ", selection:"].iter().any(|w| d.contains(w))) {
            break;
        }
    }
    out
}
