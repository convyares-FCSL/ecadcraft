//! Single-line pages (`docs/user/single-line.md`): what is drawn there stands for the project's own devices and cables, and is
//! never a wire.
//!
//! [`H::check`] compares each open page with a fresh projection, so a page left as it was after an edit fails there.

mod drawn;
mod nothing_counts;
mod said;

use ecad_model::{AidId, DeviceId, PageId, Pt};
use serde_json::{Value, json};

use crate::common::{H, id};

/// The three made-up symbols: a circuit breaker, a motor and a transformer. What they look like says nothing here.
pub(crate) const BREAKER: &str = "sl-breaker";
pub(crate) const MOTOR: &str = "sl-motor";
pub(crate) const TRANSFORMER: &str = "sl-transformer";

fn line(a: (f64, f64), b: (f64, f64)) -> Value {
    json!({"kind": "line", "a": [a.0, a.1], "b": [b.0, b.1]})
}

fn circle(at: (f64, f64), radius: f64) -> Value {
    json!({"kind": "circle", "center": [at.0, at.1], "radius": radius})
}

/// Put the three symbols in the project.
pub(crate) fn symbols(h: &mut H) {
    let point = |key: &str, y: f64| json!({"key": key, "at": [0, y]});
    let breaker = vec![
        line((0., 10.), (0., 4.)),
        line((0., -4.), (0., -10.)),
        line((0., -4.), (-3., 4.)),
        line((-1., 3.), (1., 5.)),
        line((-1., 5.), (1., 3.)),
    ];
    let motor = vec![line((0., 10.), (0., 5.)), circle((0., 0.), 5.)];
    let transformer = vec![line((0., 15.), (0., 10.)), circle((0., 5.), 5.), circle((0., -1.), 5.), line((0., -6.), (0., -15.))];
    let all = [
        (BREAKER, "Breaker, single-line", "Q", breaker, vec![point("1", 10.), point("2", -10.)]),
        (MOTOR, "Motor, single-line", "M", motor, vec![point("1", 10.)]),
        (TRANSFORMER, "Transformer, single-line", "T", transformer, vec![point("1", 15.), point("2", -15.)]),
    ];
    for (key, name, prefix, graphics, points) in all {
        let defaults = json!({"prefix": prefix, "join": "device"});
        h.run("symbolnew", json!({"name": name, "key": key, "graphics": graphics, "points": points, "slots": [{"text": "tag", "at": [7.5, 0], "v": "middle"}], "defaults": defaults, "drawn_for": "single_line"}))
            .unwrap_or_else(|e| panic!("{key}: {e}"));
    }
}

/// A single-line page at the end of the book, open.
pub(crate) fn page(h: &mut H) -> PageId {
    let page = id(&h.run("newpage", json!({"title": "Single-line", "type": "singleline"})).unwrap(), "page");
    h.activate(page);
    page
}

pub(crate) fn symbol(h: &mut H, key: &str, at: (f64, f64), device: Option<DeviceId>) -> Value {
    let device = device.map(|d| d.hex());
    let mut p = json!({"symbol": key, "at": [at.0, at.1]});
    if let Some(d) = device {
        p["device"] = json!(d);
    }
    h.run("singlelinesymbol", p).unwrap_or_else(|e| panic!("{key}: {e}"))
}

/// A feed from one place to another, with `extra` of its parameters.
pub(crate) fn feed(h: &mut H, from: (f64, f64), to: (f64, f64), extra: Value) -> Value {
    let mut p = json!({"from": [from.0, from.1], "to": [to.0, to.1]});
    p.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
    h.run("singlelinefeed", p).unwrap_or_else(|e| panic!("{from:?} to {to:?}: {e}"))
}

pub(crate) fn busbar(h: &mut H) -> AidId {
    let v = h.run("singlelinebusbar", json!({"from": [40, 220], "to": [300, 220], "name": "Main busbar", "supply": "400/230 V 3~ 50 Hz"}));
    id(&v.unwrap(), "aid")
}

/// Where the feed `aid` runs now.
fn path(h: &mut H, page: PageId, aid: AidId) -> Vec<Pt> {
    let doc = h.doc();
    ecad_electrical::single_line::lines_on(&doc, page).find(|l| l.aid == aid).expect("drawn").path
}

/// The texts of what is on single-line page `page`.
fn texts(h: &mut H, page: PageId) -> Vec<String> {
    use ecad_electrical::references::devices::table::Shape;
    let doc = h.doc();
    let parts = ecad_electrical::single_line::draw::parts_on_page(&doc, page, &ecad_engine::styles::draw::LOOK);
    parts.into_iter().filter_map(|p| if let Shape::Text { value, .. } = p.shape { Some(value) } else { None }).collect()
}
