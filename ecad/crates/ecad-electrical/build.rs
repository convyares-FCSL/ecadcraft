//! Folds the app's pending message files (`../ecad-app/locales/pending/*.json`, each `{locale: {id: text}}`) into one
//! `pending.json` in `OUT_DIR`, which `language::catalog` embeds beside the catalogs, so a change's new messages work
//! before they are folded into the catalogs. A file that does not read stops the build, naming it; a duplicate id is
//! left for the catalog tests to name.

use std::path::Path;

use serde_json::{Map, Value};

fn main() {
    let locales = Path::new("..").join("ecad-app").join("locales");
    println!("cargo:rerun-if-changed={}", locales.display());
    let mut merged: Map<String, Value> = Map::new();
    let mut files: Vec<_> = std::fs::read_dir(locales.join("pending"))
        .map(|entries| entries.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "json")).collect())
        .unwrap_or_default();
    files.sort();
    for f in files {
        println!("cargo:rerun-if-changed={}", f.display());
        let parsed =
            std::fs::read_to_string(&f).map_err(|e| e.to_string()).and_then(|t| serde_json::from_str::<Value>(&t).map_err(|e| e.to_string()));
        let Ok(Value::Object(locales)) = parsed else {
            println!("cargo:warning={}: not a JSON object of locale → {{id: text}}", f.display());
            std::process::exit(1);
        };
        for (locale, messages) in locales {
            if let (Value::Object(into), Value::Object(m)) = (merged.entry(locale).or_insert_with(|| Value::Object(Map::new())), messages) {
                into.extend(m);
            }
        }
    }
    let out = std::env::var("OUT_DIR").map(|d| Path::new(&d).join("pending.json"));
    match out.map_err(|e| e.to_string()).and_then(|p| std::fs::write(p, Value::Object(merged).to_string()).map_err(|e| e.to_string())) {
        Ok(()) => {}
        Err(e) => {
            println!("cargo:warning=pending.json: {e}");
            std::process::exit(1);
        }
    }
}
