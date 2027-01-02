//! What the loader of an AppImage holds from others, and its licences.
//!
//! An AppImage starts with a small program of the AppImage project (type2-runtime), which opens the file and starts ours in it. It is a
//! separate program, linked with nothing of ours. It holds libfuse, which is under the LGPL: the one thing of that family that is given
//! out, by name ([`LGPL`]), and only there. No package of ours may use such a licence ([`mod@crate::licences`]).
//!
//! Its texts are in [`FOLDER`], with a list of what it holds and the SHA-256 of the release they were read for, so another loader is
//! refused until its texts are read again.

use std::path::Path;

use serde_json::Value;

use crate::licence_texts::{Found, read_text};

/// The texts, in the checkout's folder.
const FOLDER: &str = "licenses/appimage-runtime-20251108";
/// The list in it.
const LIST: &str = "holds.json";
/// The one library of the GPL family, by how its name starts, and its licence.
const LGPL: (&str, &str) = ("libfuse ", "LGPL-2.1-only");

/// What the loader holds, each thing with its texts, for the checkout at `root`. `allowed` says which licences we accept anywhere.
///
/// # Errors
/// The owner has not agreed to it, a licence is not accepted, or a text is not there.
pub(crate) fn holds(root: &Path, allowed: &dyn Fn(&str) -> bool) -> Result<Vec<Found>, String> {
    read(&list(root)?, allowed, &|file| read_text(&root.join(FOLDER).join(file)))
}

/// Checks that `loader` is the one the texts were read for.
///
/// # Errors
/// It is another, or cannot be read.
pub(crate) fn check_loader(root: &Path, loader: &Path) -> Result<(), String> {
    let (list, arch) = (list(root)?, std::env::consts::ARCH);
    let wanted = list["sha256"][arch].as_str().ok_or_else(|| fault(&format!("no SHA-256 for {arch}")))?;
    let is = crate::sha256(loader)?;
    if is == wanted { Ok(()) } else { Err(format!("{} is not the loader whose licences are in {FOLDER}: its SHA-256 is {is}", loader.display())) }
}

fn list(root: &Path) -> Result<Value, String> {
    let text = std::fs::read_to_string(root.join(FOLDER).join(LIST)).map_err(|e| fault(&e.to_string()))?;
    serde_json::from_str(&text).map_err(|e| fault(&e.to_string()))
}

fn fault(what: &str) -> String {
    format!("{FOLDER}/{LIST}: {what}")
}

fn read(list: &Value, allowed: &dyn Fn(&str) -> bool, text: &dyn Fn(&str) -> Result<String, String>) -> Result<Vec<Found>, String> {
    if list["owner"].as_str() != Some("yes") || list["reason"].as_str().is_none_or(|r| r.trim().is_empty()) {
        return Err(fault("it needs its reason and the owner's \"yes\""));
    }
    let word = |thing: &Value, key: &str| {
        let word = thing[key].as_str().filter(|w| !w.is_empty()).map(str::to_string);
        word.ok_or_else(|| fault(&format!("a thing has no {key}")))
    };
    let mut found = Vec::new();
    for thing in list["holds"].as_array().into_iter().flatten() {
        let (name, licence, from) = (word(thing, "name")?, word(thing, "licence")?, word(thing, "from")?);
        if !(allowed(&licence) || (name.starts_with(LGPL.0) && licence == LGPL.1)) {
            return Err(fault(&format!("{name}: {licence} is not accepted")));
        }
        let files = thing["texts"].as_array().into_iter().flatten().filter_map(Value::as_str);
        let texts = files.map(|f| text(f).map_err(|e| fault(&format!("{name}: {f}: {e}")))).collect::<Result<Vec<_>, _>>()?;
        if texts.is_empty() {
            return Err(fault(&format!("{name} names no text")));
        }
        found.push(Found { name, licence, from, texts });
    }
    if found.is_empty() { Err(fault("nothing in it")) } else { Ok(found) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn only_libfuse_may_be_under_the_lgpl_and_only_with_the_owners_yes() {
        let of = |owner: &str, name: &str, licence: &str, texts: &[&str]| {
            let thing = json!({"name": name, "licence": licence, "from": "x", "texts": texts});
            read(&json!({"owner": owner, "reason": "why", "holds": [thing]}), &|l| l == "MIT", &|f| Ok(f.to_string()))
        };
        assert!(of("yes", "libfuse 3.15.0", "LGPL-2.1-only", &["a"]).is_ok());
        assert!(of("yes", "other 1.0", "MIT", &["a"]).is_ok());
        assert!(of("waiting", "libfuse 3.15.0", "LGPL-2.1-only", &["a"]).is_err());
        assert!(of("yes", "other 1.0", "LGPL-2.1-only", &["a"]).is_err());
        assert!(of("yes", "libfuse 3.15.0", "GPL-2.0-only", &["a"]).is_err());
        assert!(of("yes", "libfuse 3.15.0", "LGPL-2.1-only", &[]).is_err());
    }

    #[test]
    fn another_loader_is_refused() {
        let dir = tempfile::Builder::new().prefix("ecad-xtask-loader-").tempdir().unwrap();
        let loader = dir.path().join("loader");
        std::fs::write(&loader, "another").unwrap();
        assert!(check_loader(&crate::ecad_root().unwrap(), &loader).unwrap_err().contains("is not the loader"));
    }
}
