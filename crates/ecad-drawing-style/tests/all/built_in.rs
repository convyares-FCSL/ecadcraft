//! Every default value and every terminal type the program brings, held to `built_in.txt`: a line for each, as it reads. The values are
//! those of the registry, of each field and each built-in style of the catalogues, and the settings `ecad-model` computes with.

use ecad_drawing_style::REGISTRY;
use ecad_electrical::terminal_strips::terminal_blocks::TYPES;
use ecad_model::StyleRef;
use ecad_model::naming::builtins::builtins;
use ecad_model::registry::styles::Catalogue;
use ecad_model::registry::{Resolved, Source, Value};

/// A value with its kind, so that the number 2 is not the text `2`.
fn said(value: Value<'static>) -> String {
    format!("{value:?} `{}`", Resolved { value, from: Source::Builtin }.text())
}

fn catalogue(c: &'static Catalogue, out: &mut Vec<String>) {
    out.extend(c.fields.iter().map(|f| format!("fields.{}.{} = {}", c.catalogue, f.key, said(f.builtin()))));
    for b in c.builtins {
        out.push(format!("styles.{}.{} {:?}", c.catalogue, b.id, b.name));
        out.extend(b.values().iter().map(|(k, v)| format!("styles.{}.{}.{k} = {}", c.catalogue, b.id, said(*v))));
        // What is read from a default value stands with the style's own.
        let id = StyleRef::Builtin(b.id.into());
        let by = c.fields.iter().filter_map(|f| Some((f.key, c.said_by.and_then(|of| of(&id, f.key))?.builtin())));
        out.extend(by.map(|(k, v)| format!("styles.{}.{}.{k} = {}", c.catalogue, b.id, said(v))));
    }
}

fn now() -> Vec<String> {
    let mut out: Vec<String> = REGISTRY.sets().flat_map(|s| s.valued()).map(|e| format!("{} = {}", e.key, said(e.builtin()))).collect();
    REGISTRY.catalogues().for_each(|c| catalogue(c, &mut out));
    let b = builtins();
    let (tags, wires) = ((b.tag_padding, b.tag_dash, b.tag_case), (b.wire_digits, b.colour_style));
    out.push(format!("the model: tags {tags:?}, wires {wires:?}, pages {} {:?}, references {:?}", b.page_number_step, b.sheet, b.reference_style));
    for t in TYPES.iter() {
        let levels: Vec<&str> = (1..=t.count()).filter(|_| t.multi()).map(|n| t.starter_key(Some(n)).into()).collect();
        let (names, keys) =
            (t.builtin_level_names(), t.bridge_keys().iter().map(|g| g.iter().map(ToString::to_string).collect()).collect::<Vec<Vec<_>>>());
        let has = (t.levels.join(","), t.decks, names.join(","), keys, t.breaks, t.pe_level, t.passes_through());
        out.push(format!(
            "type {} | {:?} | {:?} | {:?} | {has:?} | {levels:?} | {:x}",
            t.key_word(),
            t.offer,
            t.name,
            t.word,
            ecad_electrical::symbols::catalogue::starter(t.key).id.0
        ));
    }
    out
}

#[test]
fn every_value_and_terminal_type_is_what_the_record_says() {
    let now = now();
    let record: Vec<&str> = include_str!("built_in.txt").lines().collect();
    let changed: Vec<String> = now.iter().zip(&record).filter(|(n, r)| n != *r).map(|(n, r)| format!("  is  {n}\n  was {r}")).collect();
    assert!(changed.is_empty(), "changed; if it is meant, put the new line in built_in.txt:\n{}", changed.join("\n"));
    assert_eq!(now.len(), record.len(), "one line for each:\n{}", now.join("\n"));
}
