//! What's new in this build's release, as Home shows it: the release's What's new files
//! (`docs/user/whats-new/*.md`, joined by the build), read as areas with one line per change.
//!
//! # Semantics
//! - A `## ` line starts an area; a `- ` line is one change of the area above it (one before any area belongs to
//!   an area with no name). Other lines are left out.
//! - The marks of emphasis and code (`**`, `` ` ``) are dropped: Home shows plain sentences.

/// The joined What's new files of this build.
const TEXT: &str = include_str!(concat!(env!("OUT_DIR"), "/whats_new.md"));

/// One area of the release and its changes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Area {
    /// The area's name (empty for changes before any heading).
    pub name: String,
    /// One plain sentence per change.
    pub changes: Vec<String>,
}

/// This build's areas, in the order of the files.
#[must_use]
pub fn areas() -> Vec<Area> {
    parse(TEXT)
}

/// The release this build is, without a `-dev` mark: `0.2.6`.
#[must_use]
pub fn release() -> &'static str {
    let v = env!("CARGO_PKG_VERSION");
    v.split('-').next().unwrap_or(v)
}

/// `text` read as areas; see the module's semantics.
#[must_use]
pub fn parse(text: &str) -> Vec<Area> {
    let plain = |s: &str| s.replace("**", "").replace('`', "").trim().to_string();
    let mut out: Vec<Area> = Vec::new();
    for line in text.lines() {
        let line = line.trim_end();
        if let Some(name) = line.strip_prefix("## ") {
            out.push(Area { name: plain(name), changes: Vec::new() });
        } else if let Some(change) = line.strip_prefix("- ") {
            if out.is_empty() {
                out.push(Area { name: String::new(), changes: Vec::new() });
            }
            if let Some(a) = out.last_mut() {
                a.changes.push(plain(change));
            }
        }
    }
    out.retain(|a| !a.changes.is_empty());
    out
}
