//! Which component each device of the panel is, as `export` reads it.
//!
//! Excludes: where each is located (`location`).

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Value, json};

use crate::design::Built;
use crate::record;
use crate::role::Role;

/// One device of the panel and what it is in 3D now.
#[derive(Debug, Clone)]
pub(crate) struct Stood {
    pub(crate) id: String,
    /// Its tag, or its id with none.
    pub(crate) name: String,
    /// The one component that is this device, by its place in the list read, or why there is no such one.
    pub(crate) component: Result<usize, String>,
}

/// Every device of the record `panel`, then any other that a part carries.
pub(crate) fn stand(panel: &Value, built: &[Built]) -> Vec<Stood> {
    let mut devices: Vec<(String, String)> =
        record::devices(panel).filter_map(|d| d["id"].as_str().map(|id| (id.to_string(), d["tag"].as_str().unwrap_or(id).to_string()))).collect();
    let mut holders: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    for (i, c) in built.iter().enumerate().filter(|(_, c)| c.role == Role::Device) {
        if let Some(id) = c.device.as_deref() {
            holders.entry(id).or_default().push(i);
        }
    }
    let known: BTreeSet<String> = devices.iter().map(|(id, _)| id.clone()).collect();
    devices.extend(holders.keys().filter(|id| !known.contains(**id)).map(|id| ((*id).to_string(), (*id).to_string())));
    let mut stood = Vec::new();
    for (id, name) in devices {
        let carriers = holders.get(id.as_str()).map(Vec::as_slice).unwrap_or_default();
        let with_body: Vec<usize> = carriers.iter().copied().filter(|i| built.get(*i).is_some_and(|c| !c.bodies.is_empty())).collect();
        let component = match with_body.as_slice() {
            [i] => Ok(*i),
            [] if carriers.is_empty() => Err("has no part assigned".to_string()),
            [] => Err("has no body in 3D".to_string()),
            several => Err(format!("is in 3D {} times", several.len())),
        };
        stood.push(Stood { id, name, component });
    }
    stood
}

/// What was left out, each named, those left out for one reason together: `-K1, -K2 (why), -K3 (why)`.
pub(crate) fn left_off(devices: &[(String, String)]) -> String {
    let mut reasons: Vec<(&str, Vec<&str>)> = Vec::new();
    for (name, why) in devices {
        match reasons.iter_mut().find(|(w, _)| w == why) {
            Some((_, names)) => names.push(name),
            None => reasons.push((why, vec![name])),
        }
    }
    reasons.iter().map(|(why, names)| format!("{} ({why})", names.join(", "))).collect::<Vec<_>>().join(", ")
}

/// What a view of the component `of` draws: all of it but what is nested in it and something of the panel itself.
pub(crate) fn drawn_of(built: &[Built], of: &Built) -> Value {
    let hidden: Vec<&Vec<Value>> = built.iter().filter(|c| c.is_inside(of)).map(|c| &c.path).collect();
    let mut draws = json!({"source": {"occurrences": [of.path]}});
    if !hidden.is_empty() {
        draws["hide"] = json!(hidden);
    }
    draws
}
