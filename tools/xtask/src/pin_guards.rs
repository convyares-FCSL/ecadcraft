//! Libraries taken from git are held to one exact commit.
//!
//! - every `git` dependency and patch in an ECAD `Cargo.toml` names its commit in full (`rev`, 40 characters):
//!   no branch, no bare tag, no short form;
//! - every one of them comes from a `storytold` repository;
//! - all of the shared Craft libraries ([`SHARED`]) are at the same commit, so no part of them is built twice.
//!
//! The OPC UA library is held to one version ([`super::layers::OPC_UA_VERSION`]) with all of its crates, which `Cargo.lock` has.
//!
//! Textual, one dependency a line, as the manifests are written.

use std::path::PathBuf;

use serde_json::Value;

use super::*;

/// The shared libraries' repository.
const SHARED: &str = "https://github.com/storytold/craft-libs";

/// The value of `key = "…"` on `line`.
fn value<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    let (_, rest) = line.split_once(&format!("{key} = \""))?;
    rest.split_once('"').map(|(v, _)| v)
}

/// What is wrong with the git dependencies of `manifests` (path and text).
fn pin_faults(manifests: &[(String, String)]) -> Vec<String> {
    let mut out = Vec::new();
    let mut shared: Option<&str> = None;
    for (path, text) in manifests {
        for (n, line) in text.lines().enumerate().filter(|(_, l)| !l.trim_start().starts_with('#')) {
            let Some(url) = value(line, "git") else { continue };
            let place = format!("{path}:{}", n + 1);
            if !url.starts_with("https://github.com/storytold/") {
                out.push(format!("{place}: {url} (a git dependency comes from a storytold repository)"));
            }
            let Some(rev) = value(line, "rev").filter(|r| r.len() == 40 && r.chars().all(|c| c.is_ascii_hexdigit())) else {
                out.push(format!("{place}: {url} names no exact commit (`rev`, all 40 characters)"));
                continue;
            };
            if url.trim_end_matches(".git") == SHARED {
                let first = *shared.get_or_insert(rev);
                if first != rev {
                    out.push(format!("{place}: craft-libs at {rev}, elsewhere at {first} (one commit for all of craft-libs)"));
                }
            }
        }
    }
    out
}

/// The crates of the OPC UA library in the lock file `text` that are at another version.
fn opc_ua_faults(text: &str) -> Vec<String> {
    let package = |part: &str| {
        let version = value(part, "version")?;
        value(part, "name").filter(|name| name.starts_with(OPC_UA) && version != OPC_UA_VERSION).map(|name| (name.to_owned(), version.to_owned()))
    };
    let moved = text.split("[[package]]").filter_map(package);
    moved
        .map(|(name, version)| {
            format!("Cargo.lock: {name} is at {version}, and the OPC UA library is held to {OPC_UA_VERSION} with all of its crates")
        })
        .collect()
}

pub(crate) fn violations(meta: &Value) -> Result<Vec<String>, String> {
    let root = PathBuf::from(meta["workspace_root"].as_str().ok_or("cargo metadata: no workspace root")?);
    let mut paths = vec![root.join("Cargo.toml")];
    paths.extend(classed_packages(meta)?.into_iter().filter_map(|(_, _, dir, _)| dir).map(|d| d.join("Cargo.toml")));
    let read = |p: PathBuf| {
        let text = std::fs::read_to_string(&p).map_err(|e| format!("{}: {e}", p.display()))?;
        Ok((p.strip_prefix(&root).unwrap_or(&p).to_string_lossy().replace('\\', "/"), text))
    };
    // A checkout without one has nothing that could have moved: cargo refuses it where it is asked for `--locked`.
    let lock = match std::fs::read_to_string(root.join("Cargo.lock")) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        read => read.map_err(|e| format!("Cargo.lock: {e}"))?,
    };
    let mut out = pin_faults(&paths.into_iter().map(read).collect::<Result<Vec<_>, String>>()?);
    out.extend(opc_ua_faults(&lock));
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_crate_of_the_opc_ua_library_that_moved_is_found() {
        let lock = |name: &str, version: &str| format!("[[package]]\nname = \"{name}\"\nversion = \"{version}\"\nsource = \"registry\"\n\n");
        assert_eq!(opc_ua_faults(&(lock("async-opcua", "0.20.1") + &lock("async-opcua-types", "0.20.1") + &lock("serde", "1.0.0"))).len(), 0);
        assert_eq!(opc_ua_faults(&(lock("async-opcua", "0.20.1") + &lock("async-opcua-types", "0.20.2"))).len(), 1);
    }

    #[test]
    fn a_library_without_one_exact_commit_is_refused() {
        let (a, b) = ("a".repeat(40), "b".repeat(40));
        let lib = |name: &str, at: &str| format!("{name} = {{ git = \"{SHARED}\", {at} }}\n");
        let rows = [
            (lib("x", &format!("rev = \"{a}\"")), 0, "an exact commit"),
            (lib("x", "branch = \"main\""), 1, "a branch"),
            (lib("x", "tag = \"v1\""), 1, "a tag, which can be moved"),
            (lib("x", "rev = \"aaaaaaaa\""), 1, "a short commit"),
            (format!("x = {{ git = \"{SHARED}\" }}\n"), 1, "nothing"),
            (lib("x", &format!("rev = \"{a}\"")) + &lib("y", &format!("rev = \"{b}\"")), 1, "two commits of the shared libraries"),
            (format!("x = {{ git = \"https://github.com/someone/x\", rev = \"{a}\" }}\n"), 1, "somebody else's repository"),
            (format!("# {}", lib("x", "branch = \"main\"")), 0, "a comment"),
        ];
        for (text, n, what) in rows {
            assert_eq!(pin_faults(&[("Cargo.toml".into(), text)]).len(), n, "{what}");
        }
    }
}
