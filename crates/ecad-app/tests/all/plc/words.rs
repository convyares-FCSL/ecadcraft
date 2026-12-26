//! The PLC's words (`docs/design/plc.md`): a person reads node, slot and PLC type, never the makers' rack, station, card or
//! module, and PLC variable, never PLC tag. Reads every message of the catalog, the text written in the PLC feature's own sources, and the names its
//! defaults, fields, checks and symbols show; and the names of the commands, their keys and answers, the settings and what the file keeps.

use std::path::{Path, PathBuf};

/// The makers' words for a node and a slot.
const OLD: [&str; 8] = ["rack", "racks", "station", "stations", "card", "cards", "module", "modules"];

fn words(t: &str) -> impl Iterator<Item = String> {
    t.split(|c: char| !c.is_alphanumeric() && c != '_').map(str::to_lowercase).filter(|w| !w.is_empty())
}

/// `t` without its `{placeholders}` and its `` `keys and commands` ``, which are a command's names.
fn said(t: &str) -> String {
    let (mut out, mut depth, mut key) = (String::new(), 0_u32, false);
    for c in t.chars() {
        match c {
            '`' => key = !key,
            '{' if !key => depth += 1,
            '}' if !key => depth = depth.saturating_sub(1),
            _ if depth == 0 && !key => out.push(c),
            _ => {}
        }
    }
    out
}

fn old_word(t: &str) -> Option<String> {
    let t = said(t);
    if t.contains("PLC tag") {
        return Some("PLC tag".into());
    }
    words(&t).find(|w| OLD.contains(&w.as_str()))
}

fn files(dir: &Path, out: &mut Vec<PathBuf>) {
    if dir.is_file() {
        return out.push(dir.to_path_buf());
    }
    for e in std::fs::read_dir(dir).unwrap().flatten() {
        files(&e.path(), out);
    }
}

/// The English messages: id and text (each form of a plural).
fn messages() -> Vec<(String, String)> {
    let mut found = Vec::new();
    files(&Path::new(env!("CARGO_MANIFEST_DIR")).join("locales"), &mut found);
    let mut out = Vec::new();
    for f in found {
        let pending = f.parent().is_some_and(|d| d.ends_with("pending")) && f.extension().is_some_and(|x| x == "json");
        if !pending && !f.ends_with("en.json") {
            continue;
        }
        let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&f).unwrap()).unwrap();
        let en = if pending { v["en"].as_object().cloned().unwrap_or_default() } else { v.as_object().unwrap().clone() };
        for (id, t) in en {
            match t {
                serde_json::Value::String(t) => out.push((id, t)),
                serde_json::Value::Object(forms) => out.extend(forms.values().filter_map(|t| Some((id.clone(), t.as_str()?.to_string())))),
                _ => {}
            }
        }
    }
    out
}

/// The string literals of a source file, but for its comments and unit tests.
fn literals(source: &str) -> Vec<String> {
    let source = source.split("#[cfg(test)]").next().unwrap_or_default();
    let mut out = Vec::new();
    for line in source.lines().filter(|l| !l.trim_start().starts_with("//")) {
        let line = line.replace("\\\"", "\u{201d}").replace("'\"'", "");
        out.extend(line.split('"').skip(1).step_by(2).map(str::to_string));
    }
    out
}

/// Text rather than a key, an id or a word of a command: it has a space or a capital.
fn is_text(t: &str) -> bool {
    let t = said(t);
    let t = t.trim();
    (t.contains(' ') || t.starts_with(char::is_uppercase)) && !t.starts_with("ecad.")
}

#[test]
fn everything_a_person_reads_of_the_plc_says_node_slot_and_plc_type() {
    let mut wrong = Vec::new();
    let all = messages();
    for (id, t) in &all {
        let plc =
            id.contains("plc") || words(&said(t)).any(|w| ["plc", "channel", "channels", "slot", "slots", "node", "nodes"].contains(&w.as_str()));
        // A panel of the window is a card too, and a marker card is a part; a rack or a station is only ever a PLC's.
        let hit = old_word(t).filter(|w| plc || w.starts_with("rack") || w.starts_with("station"));
        wrong.extend(hit.map(|w| format!("message {id}: \"{t}\" says {w}")));
    }
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut sources = Vec::new();
    for at in ["ecad-app/src/plc", "ecad-electrical/src/plc", "ecad-engine/src/plc", "ecad-electrical/src/properties/commands/plc.rs"] {
        files(&crates.join(at), &mut sources);
    }
    for f in &sources {
        for t in literals(&std::fs::read_to_string(f).unwrap()).iter().filter(|t| is_text(t)) {
            wrong.extend(old_word(t).map(|w| format!("{}: \"{t}\" says {w}", f.display())));
        }
    }
    let labels = ecad_electrical::defaults::plc::ENTRIES
        .iter()
        .map(|e| e.label.to_string())
        .chain(ecad_model::objects::fields::FieldId::ALL.iter().filter(|f| f.word().starts_with("plc.")).map(|f| f.label().to_string()))
        .chain(ecad_electrical::checks::Kind::ALL.iter().map(|k| k.words().to_string()).filter(|w| w.contains("PLC") || w.contains("lot")))
        .chain(ecad_electrical::plc::node::SlotKind::ALL.into_iter().flat_map(|t| {
            let symbol = t.body().map(|k| ecad_electrical::symbols::catalogue::starter(k).name.to_string());
            [t.noun().to_string(), t.shown().to_string(), ecad_electrical::plc::overview::type_name(t).to_string()].into_iter().chain(symbol)
        }));
    let labels: Vec<String> = labels.collect();
    wrong.extend(labels.iter().filter_map(|t| old_word(t).map(|w| format!("label \"{t}\" says {w}"))));
    assert!(all.len() > 1000 && sources.len() > 10 && labels.len() > 30, "it read them");
    assert!(wrong.is_empty(), "{} still say a maker's word:\n{}", wrong.len(), wrong.join("\n"));
}

/// The names in a schema: its properties, and the words a value can be.
fn names(schema: &serde_json::Value, out: &mut Vec<String>) {
    match schema {
        serde_json::Value::Object(o) => {
            for (k, v) in o {
                match (k.as_str(), v) {
                    ("properties", serde_json::Value::Object(p)) => out.extend(p.keys().cloned()),
                    ("const", serde_json::Value::String(t)) => out.push(t.clone()),
                    ("enum", serde_json::Value::Array(a)) => out.extend(a.iter().filter_map(|t| Some(t.as_str()?.to_string()))),
                    _ => {}
                }
                names(v, out);
            }
        }
        serde_json::Value::Array(a) => a.iter().for_each(|v| names(v, out)),
        _ => {}
    }
}

/// Every key of a stored value.
fn keys(v: &serde_json::Value, out: &mut Vec<String>) {
    match v {
        serde_json::Value::Object(o) => o.iter().for_each(|(k, v)| {
            out.push(k.clone());
            keys(v, out);
        }),
        serde_json::Value::Array(a) => a.iter().for_each(|v| keys(v, out)),
        _ => {}
    }
}

/// The maker's word in a name (`plcracks`, `card_tag`). Terminal markers and a drive's memory come on a card of their own.
fn old_name(name: &str) -> Option<&'static str> {
    if ["marker_card", "memory_card"].iter().any(|k| name.contains(k)) {
        return None;
    }
    let part = |w: &str| name.split(['_', '-', '.']).any(|p| p == w || p.strip_suffix('s') == Some(w));
    ["rack", "station", "card", "module"].into_iter().find(|w| part(w) || (name.starts_with("plc") && name.contains(w)))
}

#[test]
fn commands_settings_checks_and_the_file_name_the_plc_as_a_person_does() {
    let mut all: Vec<(String, String)> = Vec::new();
    let mut plc_keys: Vec<(String, String)> = Vec::new();
    for c in ecad_engine::commands::specs() {
        all.push(("command".into(), c.id.to_string()));
        for schema in [ecad_engine::commands::schema_of(c.id), ecad_engine::commands::reply_schema_of(c.id)].into_iter().flatten() {
            let mut found = Vec::new();
            names(&schema, &mut found);
            all.extend(found.into_iter().map(|n| (c.id.to_string(), n)));
        }
    }
    all.extend(ecad_electrical::defaults::plc::ENTRIES.iter().map(|e| ("setting".into(), e.key.to_string())));
    all.extend(ecad_electrical::checks::Kind::ALL.iter().map(|k| ("check".into(), k.name().to_string())));
    all.extend(ecad_model::objects::fields::FieldId::ALL.iter().map(|f| ("field".into(), f.word().to_string())));
    all.extend(ecad_electrical::releases::release::LISTS.iter().map(|l| ("release list".into(), l.id.to_string())));
    let mut filled = ecad_model::objects::plc::PlcSlot { node: Some(ecad_model::DeviceId(1)), slot_number: Some(2), ..Default::default() };
    let signal = ecad_model::objects::plc::Signal::DigitalIn(ecad_model::objects::plc::DigitalSignal::Dc24v);
    let mut group = ecad_model::objects::plc::ChannelGroup::new(signal, 8);
    let named = ecad_model::objects::plc::Channel { plc_variable: ecad_model::objects::plc::PlcVariable::new("Pump_Run").ok(), ..Default::default() };
    group.channels.insert(0, named);
    filled.groups = vec![group];
    for stored in [ecad_model::DeviceType::PlcSlot(filled), ecad_model::DeviceType::PlcNode(Default::default())] {
        let mut found = Vec::new();
        keys(&serde_json::to_value(stored).unwrap(), &mut found);
        plc_keys.extend(found.into_iter().map(|k| ("file".to_string(), k)));
    }
    let has = |k: &str| plc_keys.iter().any(|(_, n)| n == k);
    assert!(["plc_node", "plc_slot", "node", "slot_number", "plc_type", "plc_variable"].into_iter().all(has), "{plc_keys:?}");
    assert!(!has("tag"), "a channel has a PLC variable: {plc_keys:?}");
    let channel = ecad_engine::commands::schema_of("plcchannel").unwrap();
    assert!(channel["properties"]["plc_variable"].is_object() && channel["properties"]["tag"].is_null(), "{channel}");
    let place = ecad_engine::commands::schema_of("place").unwrap();
    assert!(place["properties"]["slot_number"].is_object() && place["properties"]["slot"].is_null(), "a slot is not its number: {place}");
    all.extend(plc_keys);
    let wrong: Vec<String> = all.iter().filter_map(|(at, n)| old_name(n).map(|w| format!("{at}: {n} says {w}"))).collect();
    assert!(all.len() > 1000, "it read them");
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
