//! The message catalogs (`locales/`) agree with each other: a translation carries the same id, the same
//! `{placeholders}` and the same shape (text or plural) as its English; every status entry names a
//! message of its language; and a pending file adds only new ids.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use ecad_app::text;

fn locales() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("locales")
}

fn read(path: &Path) -> serde_json::Value {
    let raw = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&raw).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// A message's placeholder names and whether it is a plural (its forms joined by `|`).
fn shape(text: &str) -> (BTreeSet<String>, bool) {
    let names = text.split('{').skip(1).filter_map(|s| s.split_once('}').map(|(n, _)| n.to_string())).collect();
    (names, text.contains('|'))
}

#[test]
fn each_translation_has_the_id_placeholders_and_shape_of_its_english() {
    let english: BTreeMap<_, _> = text::messages("en").into_iter().collect();
    let mut problems = Vec::new();
    for lang in ["fr", "de"] {
        for (id, t) in text::messages(lang) {
            match english.get(id) {
                None => problems.push(format!("{lang}: {id} is not in English")),
                Some(en) if shape(en) != shape(t) => problems.push(format!("{lang}: {id}: {t:?} does not match {en:?}")),
                Some(_) => {}
            }
        }
    }
    assert!(problems.is_empty(), "{problems:#?}");
}

#[test]
fn each_status_entry_names_a_message_of_its_language_and_says_draft_or_checked() {
    let mut problems = Vec::new();
    for lang in ["fr", "de"] {
        let ids: BTreeSet<_> = text::messages(lang).into_iter().map(|(id, _)| id).collect();
        let status = read(&locales().join(format!("{lang}.status.json")));
        for (id, entry) in status.as_object().into_iter().flatten() {
            if !ids.contains(id.as_str()) {
                problems.push(format!("{lang}.status.json: {id} has no {lang} message"));
            }
            if !matches!(entry["status"].as_str(), Some("draft" | "checked")) {
                problems.push(format!("{lang}.status.json: {id}: status is {}", entry["status"]));
            }
        }
    }
    assert!(problems.is_empty(), "{problems:#?}");
}

#[test]
fn a_pending_file_adds_only_ids_no_catalog_or_other_pending_file_has() {
    let mut seen: BTreeMap<(String, String), String> = BTreeMap::new();
    for lang in ["en", "fr", "de"] {
        for id in read(&locales().join(format!("{lang}.json"))).as_object().into_iter().flatten().map(|(id, _)| id) {
            seen.insert((lang.to_string(), id.clone()), format!("{lang}.json"));
        }
    }
    let mut files: Vec<_> = std::fs::read_dir(locales().join("pending"))
        .map(|d| d.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "json")).collect())
        .unwrap_or_default();
    files.sort();
    let mut problems = Vec::new();
    for f in files {
        let name = f.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        for (lang, messages) in read(&f).as_object().into_iter().flatten() {
            for id in messages.as_object().into_iter().flatten().map(|(id, _)| id) {
                if let Some(first) = seen.insert((lang.clone(), id.clone()), name.clone()) {
                    problems.push(format!("{name}: {lang} {id} is already in {first}"));
                }
            }
        }
    }
    assert!(problems.is_empty(), "{problems:#?}");
}

/// ECAD's command labels and menu words are drawn by CADCraft, which finds their translation by the
/// English, so each must be an English message (`cmd.<command id>`, `menu.<word>`).
#[test]
fn every_command_label_and_menu_word_is_an_english_message() {
    let english: BTreeSet<&str> = text::messages("en").into_iter().map(|(_, t)| t).collect();
    let mut missing = BTreeMap::new();
    for spec in ecad_engine::commands::specs() {
        if !english.contains(spec.label) {
            missing.insert(format!("cmd.{}", spec.id), spec.label.to_string());
        }
        for word in spec.menu {
            if !english.contains(word) {
                let slug: String =
                    word.to_lowercase().split(|c: char| !c.is_ascii_alphanumeric()).filter(|w| !w.is_empty()).collect::<Vec<_>>().join("_");
                missing.insert(format!("menu.{slug}"), word.to_string());
            }
        }
    }
    let lines: Vec<String> = missing.iter().map(|(id, e)| format!("{id:?}: {e:?},")).collect();
    assert!(lines.is_empty(), "add these to a pending file in locales/pending:\n{}", lines.join("\n"));
}

/// A word with two meanings has two ids (`plc.tag`, `cables.editor.tag`); English kept as data (a Core
/// property row's "Tag") still finds one of them, the re-key map's, and is translated.
#[test]
fn english_two_ids_share_is_still_translated_through_the_rekey_map() {
    let english: BTreeMap<_, _> = text::messages("en").into_iter().collect();
    let shared = english.iter().filter(|(_, t)| english.values().filter(|o| o == t).count() > 1).map(|(_, t)| *t).collect::<BTreeSet<_>>();
    assert!(!shared.is_empty(), "the catalog has words with two meanings");
    let untranslated: Vec<&str> = shared.iter().copied().filter(|t| !t.contains('|') && text::scope("fr", || text::label(t)) == *t).collect();
    assert!(untranslated.is_empty(), "{untranslated:?}");
}
