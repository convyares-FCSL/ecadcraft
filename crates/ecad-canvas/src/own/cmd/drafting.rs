// Adapted from CADCraft, Copyright (c) 2026 ArtCraft Team and the CADCraft contributors, MIT OR Apache-2.0.
//! What helps drawing by hand: ORTHO, GRID, SNAP, POLAR and OTRACK on and off, and DSETTINGS for their steps.

use serde_json::{Value, json};

use super::params::{f64_opt, point_param};
use crate::own::doc::HVal;
use crate::own::session::{CommandSpec, Result, Run, Session, Settings, always, from_degrees};

pub(super) fn specs() -> Vec<CommandSpec> {
    let switch = |id, label, key, run: Run| {
        CommandSpec::new(id, label, run).key(key).params("{on?: bool (default: the other way)}").enabled(always).noundo().transparent()
    };
    vec![
        switch("ortho", "Ortho Mode", "F8", |s, p| turn(s, p, |st| &mut st.orthomode, "Ortho")),
        switch("grid", "Grid Display", "F7", |s, p| turn(s, p, |st| &mut st.gridmode, "Grid")),
        switch("snap", "Snap Mode", "F9", |s, p| turn(s, p, |st| &mut st.snapmode, "Snap")),
        switch("polar", "Polar Tracking", "F10", |s, p| turn(s, p, |st| &mut st.polarmode, "Polar")),
        switch("otrack", "Object Snap Tracking", "F11", |s, p| turn(s, p, |st| &mut st.otrack, "Object Snap Tracking")),
        CommandSpec::new("dsettings", "Drafting Settings...", settings)
            .menu(&["Tools", "Drafting Settings..."])
            .alias(&["ds", "se"])
            .params("{snapunit?: [x, y], gridunit?: [x, y], polarang? (degrees), gridmajor?}")
            .enabled(always),
    ]
}

fn turn(s: &mut Session, p: &Value, of: fn(&mut Settings) -> &mut bool, name: &str) -> Result<Value> {
    let setting = of(&mut s.settings);
    let on = p.get("on").and_then(Value::as_bool).unwrap_or(!*setting);
    *setting = on;
    redraw(s);
    Ok(json!({ "on": on, "message": format!("<{name} {}>", if on { "on" } else { "off" }) }))
}

fn redraw(s: &mut Session) {
    if let Ok(st) = s.state_mut() {
        st.revision += 1;
    }
}

fn settings(s: &mut Session, p: &Value) -> Result<Value> {
    if let Some(step) = point_param(p, "snapunit").filter(|v| v.x > 0.0 && v.y > 0.0) {
        s.doc_mut()?.header.set("SNAPUNIT", HVal::Point(step.to3(0.0)));
    }
    if let Some(step) = point_param(p, "gridunit").filter(|v| v.x >= 0.0 && v.y >= 0.0) {
        s.doc_mut()?.header.set("GRIDUNIT", HVal::Point(step.to3(0.0)));
    }
    if let Some(angle) = f64_opt(p, "polarang").filter(|a| *a > 0.0) {
        s.settings.polarang = from_degrees(angle);
    }
    if let Some(n) = p.get("gridmajor").and_then(Value::as_u64) {
        s.settings.gridmajor = u32::try_from(n).unwrap_or(u32::MAX).clamp(1, 100);
    }
    redraw(s);
    Ok(serde_json::to_value(s.drafting_settings()).unwrap_or_default())
}
