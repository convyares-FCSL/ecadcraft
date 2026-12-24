//! What joins terminals has one word each: a jumper bar is the part, a bridge is a wire between two terminals of a strip,
//! and neither is a link.

use super::bar_clamps_on_the_demo::{lists, strip};
use super::bridge_clamps_on_the_demo::bridge;
use std::collections::BTreeMap;

/// Each list names a bridge as one, and never calls a jumper bar one.
#[test]
fn every_list_names_a_bridge_and_never_calls_a_jumper_bar_one() {
    let (_tmp, mut h, s) = strip("joins-words", &[""; 4], &["1-2"]);
    bridge(&mut h, s, &[[(3, 1), (4, 1)]]);
    for (what, cells) in lists(&mut h, s, "jumper_bars").into_iter().filter(|(what, _)| *what != "the CSV") {
        let named: Vec<bool> = cells.iter().map(|c| c.to_lowercase().contains("bridge")).collect();
        assert_eq!(named, [false, false, true, true], "{what}: {cells:?}");
    }
}

/// The English messages about terminals and strips: none says link.
#[test]
fn no_message_about_terminals_says_link() {
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("locales");
    let mut english: BTreeMap<String, serde_json::Value> = serde_json::from_str(&std::fs::read_to_string(folder.join("en.json")).unwrap()).unwrap();
    for f in std::fs::read_dir(folder.join("pending")).unwrap().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "json")) {
        let of: BTreeMap<String, BTreeMap<String, serde_json::Value>> = serde_json::from_str(&std::fs::read_to_string(f).unwrap()).unwrap();
        english.extend(of.get("en").cloned().unwrap_or_default());
    }
    let about = |id: &str, text: &str| id.starts_with("terminal_strips.") || text.contains("erminal") || text.contains("{strip}");
    let words = |text: &str| text.to_lowercase().split(|c: char| !c.is_alphanumeric()).map(String::from).collect::<Vec<_>>();
    let said: Vec<_> = english
        .iter()
        .map(|(id, text)| (id, text.to_string()))
        .filter(|(id, text)| about(id, text) && words(text).iter().any(|w| ["link", "links", "linked", "unlink"].contains(&w.as_str())))
        .collect();
    assert!(english.keys().any(|id| id.starts_with("terminal_strips.")), "the messages are read");
    assert!(said.is_empty(), "{said:#?}");
}
