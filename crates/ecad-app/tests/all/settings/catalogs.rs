//! The message catalogs (`locales/`) agree with each other: every message is translated, and a translation carries the same id, the same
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

/// What is wrong with translation `t` of English `en`, form by form: a different shape, a brace left
/// open or a stray one (`{n` or `n}`, which would show as typed), the form for more without every
/// placeholder, or a placeholder English does not have. The form for one may leave `{n}` out ("une").
fn mismatch(en: &str, t: &str) -> Option<&'static str> {
    if shape(en).1 != shape(t).1 {
        return Some("text and plural differ");
    }
    let forms: Vec<&str> = t.split('|').collect();
    if forms.len() != en.split('|').count() {
        return Some("a different number of plural forms");
    }
    let open_or_stray = |f: &str| {
        let mut depth = 0i32;
        f.chars().any(|c| {
            depth += match c {
                '{' => 1,
                '}' => -1,
                _ => 0,
            };
            !(0..=1).contains(&depth)
        }) || depth != 0
    };
    if forms.iter().any(|f| open_or_stray(f)) {
        return Some("a brace left open or a stray one");
    }
    let (names, _) = shape(en);
    if forms.iter().any(|f| !shape(f).0.is_subset(&names)) {
        return Some("a placeholder English does not have");
    }
    let other = en.rsplit('|').next().unwrap_or(en);
    if forms.last().is_some_and(|f| shape(f).0 != shape(other).0) {
        return Some("a placeholder missing");
    }
    None
}

#[test]
fn each_translation_has_the_id_placeholders_and_shape_of_its_english() {
    let english: BTreeMap<_, _> = text::messages("en").into_iter().collect();
    let mut problems = Vec::new();
    for lang in ["fr", "de"] {
        for (id, t) in text::messages(lang) {
            match english.get(id) {
                None => problems.push(format!("{lang}: {id} is not in English")),
                Some(en) => {
                    if let Some(why) = mismatch(en, t) {
                        problems.push(format!("{lang}: {id}: {t:?} against {en:?}: {why}"));
                    }
                }
            }
        }
    }
    assert!(problems.is_empty(), "{problems:#?}");
}

/// A message with no translation shows in English. The screens' own check (`languages.rs`) takes an English word for a mistake only
/// where there is another to show, so it does not see one that nobody translated.
#[test]
fn each_english_message_has_a_french_and_a_german_one() {
    for lang in ["fr", "de"] {
        let has: BTreeSet<_> = text::messages(lang).into_iter().map(|(id, _)| id).collect();
        let missing: Vec<_> = text::messages("en").into_iter().filter(|(id, _)| !has.contains(id)).collect();
        assert!(missing.is_empty(), "add these in {lang} to a pending file in locales/pending: {missing:#?}");
    }
}

/// The check above refuses each broken form a draft can take.
#[test]
fn a_broken_placeholder_or_plural_is_refused() {
    let en = "{n} cell marked ?|{n} cells marked ?";
    assert_eq!(mismatch(en, "{n} cellule marquée|{n} cellules marquées"), None);
    assert_eq!(mismatch(en, "une cellule|{n} cellules"), None, "the form for one may leave {{n}} out");
    for broken in [
        "{n} cellules",
        "{n} cellule|{n} cellules|{n}",
        "{n cellule|{n} cellules",
        "{n} cellule|n} cellules",
        "{n} cellule|cellules",
        "{m} cellule|{n} cellules",
    ] {
        assert!(mismatch(en, broken).is_some(), "{broken:?} passed");
    }
}

#[test]
fn each_status_entry_names_a_message_of_its_language_and_says_what_a_person_said_of_it() {
    let mut problems = Vec::new();
    for lang in ["fr", "de"] {
        let ids: BTreeSet<_> = text::messages(lang).into_iter().map(|(id, _)| id).collect();
        let status = read(&locales().join(format!("{lang}.status.json")));
        for (id, entry) in status.as_object().into_iter().flatten() {
            if !ids.contains(id.as_str()) {
                problems.push(format!("{lang}.status.json: {id} has no {lang} message"));
            }
            // A draft nobody commented on has no entry.
            let noted = entry["note"].as_str().is_some_and(|n| !n.is_empty());
            if !matches!((entry["status"].as_str(), noted), (Some("checked"), _) | (Some("draft"), true)) {
                problems.push(format!("{lang}.status.json: {id}: neither checked nor a draft with a note: {entry}"));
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

/// ECAD's command labels and menu words are drawn by the page view, which finds their translation by the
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

/// The words the re-check saw in English in French are each carried by a catalog id, so the languages worker can
/// translate them (a constant shown through `text::label` with no id stays English in every language). "ECAD"
/// is the product's name and is not translated.
#[test]
fn the_words_left_in_english_each_have_an_id() {
    let words = [
        "Home",
        "No part",
        "Not in panel",
        "Heat loss",
        "To place",
        "Enclosures",
        "Rails",
        "Layout page",
        "Has a door",
        "No door",
        "Merge into",
        "Remove unused",
    ];
    let missing: Vec<&str> = words.into_iter().filter(|w| text::id_of(w).is_none()).collect();
    assert!(missing.is_empty(), "no catalog id carries {missing:?}");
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

/// What is not built is not shown, so no message says that a thing comes later (docs/design/ui.md).
#[test]
fn no_message_says_a_thing_comes_later() {
    let later =
        ["come later", "comes later", "them later", "come with", "comes with", "(coming)", "not available yet", "not built", "for now", "until then"];
    let said: Vec<String> = text::messages("en")
        .into_iter()
        .filter(|(_, words)| later.iter().any(|w| words.to_lowercase().contains(w)))
        .map(|(id, words)| format!("{id}: {words}"))
        .collect();
    assert!(said.is_empty(), "take the control off, with its words; its roadmap row brings it back: {said:#?}");
}

/// Every check kind's words (the Show list's, and a row's text when it says no sentence of its own) are the English
/// of message `checks.kind.<its name>`, so the checks read in the language shown.
#[test]
fn every_check_kind_has_its_words_as_an_english_message() {
    let english: BTreeMap<&str, &str> = text::messages("en").into_iter().collect();
    let mut lines = Vec::new();
    for k in ecad_electrical::checks::Kind::ALL {
        let id = ecad_app::checks::kind_id(k);
        if english.get(id.as_str()) != Some(&k.words()) {
            lines.push(format!("{id:?}: {:?},", k.words()));
        }
    }
    assert!(lines.is_empty(), "add these to a pending file in locales/pending:\n{}", lines.join("\n"));
}

/// A second word for one of a part's fields ("Maker", "Artikelnummer") in a message of any language fails: the names
/// are docs/reference/fields.md's ("Shown names"), and a message says them the same way.
#[test]
fn no_message_has_a_second_word_for_a_parts_field() {
    // Per language: a second word in lower case, and what may stand right before it to make it the field's own name.
    const WORDS: [(&str, &[(&str, &[&str])]); 3] = [
        (
            "en",
            &[
                ("maker", &[]),
                ("article number", &[]),
                ("article no", &[]),
                ("order code", &[]),
                ("part number", &["manufacturer ", "supplier "]),
                ("part no", &["manufacturer ", "supplier "]),
                ("quantity", &[]),
                ("pcs", &[]),
            ],
        ),
        ("fr", &[("numéro d'article", &[]), ("numéros d'article", &[]), ("code de commande", &[]), ("référence article", &[]), ("quantité", &[])]),
        ("de", &[("artikelnummer", &[]), ("bestellnummer", &[]), ("bestellcode", &[]), ("teilenummer", &["hersteller", "lieferanten"])]),
    ];
    let mut wrong = Vec::new();
    for (language, words) in WORDS {
        for (id, text) in text::messages(language) {
            // A placeholder's name (`{maker}`) is not shown.
            let low = text.split('{').enumerate().map(|(i, s)| if i == 0 { s } else { s.split_once('}').map_or(s, |x| x.1) }).collect::<Vec<_>>();
            let low = low.join("\u{0}").to_lowercase();
            let second = |(word, before): &(&str, &[&str])| {
                low.match_indices(word).any(|(i, _)| {
                    let (head, tail) = (low.get(..i).unwrap_or_default(), low.get(i + word.len()..).unwrap_or_default());
                    // The whole word or its plural ("part not made" is no part no).
                    let more: String = tail.chars().take_while(|c| c.is_alphabetic()).collect();
                    ["", "s", "n"].contains(&more.as_str()) && !before.iter().any(|b| head.ends_with(b))
                })
            };
            if words.iter().any(second) {
                wrong.push(format!("{language} {id}: {text}"));
            }
        }
    }
    assert!(wrong.is_empty(), "a second word for a field (docs/reference/fields.md, Shown names):\n{}", wrong.join("\n"));
}

/// Every connector type, its group and its halves' descriptions, and every piece to buy with a half, has a message.
#[test]
fn every_connector_type_is_named_by_a_message() {
    use ecad_electrical::defaults::connectors::ConnectorPiece;
    let of = |f: &'static ecad_electrical::connectors::families::Family| {
        [Some(f.name.as_str()), Some(f.group.as_str()), f.socket.as_deref(), f.plug.as_deref()].into_iter().flatten()
    };
    let words = ecad_electrical::connectors::families::families().iter().flat_map(of);
    let pieces = <ConnectorPiece as ecad_model::Word>::ALL.iter().map(|p| p.name());
    let missing: BTreeSet<_> = words.chain(pieces).filter(|w| text::id_of(w).is_none()).collect();
    assert!(missing.is_empty(), "add a message for each: {missing:?}");
}

/// Every rating field has a message, by which Properties and the parts list's columns name it.
#[test]
fn every_rating_field_is_named_by_a_message() {
    let labels = <ecad_model::DeviceGroup as ecad_model::Word>::ALL.iter().flat_map(|g| g.rating_fields()).map(|f| f.label);
    let missing: BTreeSet<_> = labels.filter(|l| text::id_of(l).is_none()).collect();
    assert!(missing.is_empty(), "no message says these: {missing:#?}");
    assert_eq!(text::scope("de", || text::item_label("Rated current (A)")), "Bemessungsstrom (A)");
}

/// Every default is named by a message, on the pages of Settings and in the full list on Standard (docs/user/projects.md,
/// "The pages of Settings"), and so is the group it stands under.
#[test]
fn every_default_is_named_by_a_message() {
    let registry = &ecad_drawing_style::REGISTRY;
    let without: BTreeSet<String> = registry
        .entries()
        .flat_map(|e| [(e.key, e.label), (e.key, e.group)])
        .filter(|(_, name)| !text::has_item_label(name))
        .map(|(key, name)| format!("{key}: {name}"))
        .collect();
    assert!(without.is_empty(), "{} names stay English in every language: {without:#?}", without.len());
    // Under its group's heading a default has the short name: the end of its own message, when that says the whole.
    for language in ["fr", "de"] {
        text::scope(language, || {
            for e in registry.entries().filter(|e| e.label.contains(": ") && text::id_of(e.label).is_some()) {
                let short = text::name_in_item(e.label);
                assert!(!e.label.to_lowercase().ends_with(&short.to_lowercase()), "{language}: {} is headed {short}", e.key);
            }
        });
    }
    assert_eq!(text::scope("de", || text::name_in_item("End plate: Manufacturer")), "Hersteller");
}
