//! The PLC's words (`docs/design/plc.md`): a person reads node, slot and PLC type, never the makers' rack, station, card or
//! module, and PLC variable, never PLC tag. Reads every message of the catalog, the text written in the PLC feature's own sources, and the names its
//! defaults, fields, checks and symbols show.

use std::path::{Path, PathBuf};

/// The makers' words for a node and a slot.
const OLD: [&str; 8] = ["rack", "racks", "station", "stations", "card", "cards", "module", "modules"];

fn words(t: &str) -> impl Iterator<Item = String> {
    t.split(|c: char| !c.is_alphanumeric() && c != '_').map(str::to_lowercase).filter(|w| !w.is_empty())
}

/// `t` without its `{placeholders}` and its `` `keys and commands` ``, which keep the names they have in a command.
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
        .chain(ecad_electrical::plc::rack::CardType::ALL.into_iter().flat_map(|t| {
            let symbol = t.body().map(|k| ecad_electrical::symbols::catalogue::starter(k).name.to_string());
            [t.noun().to_string(), t.shown().to_string(), ecad_electrical::plc::overview::type_name(t).to_string()].into_iter().chain(symbol)
        }));
    let labels: Vec<String> = labels.collect();
    wrong.extend(labels.iter().filter_map(|t| old_word(t).map(|w| format!("label \"{t}\" says {w}"))));
    assert!(all.len() > 1000 && sources.len() > 10 && labels.len() > 30, "it read them");
    assert!(wrong.is_empty(), "{} still say a maker's word:\n{}", wrong.len(), wrong.join("\n"));
}
