//! What's new in this build's release, as Home shows it: the release's What's new files
//! (`docs/user/whats-new/*.md`, joined by the build), read as areas with one line per change.
//!
//! # Semantics
//! - A `## ` line starts an area; a `- ` line starts one change of the area above it (one before any area belongs to
//!   an area with no name), and the indented lines under it go on with it. Other lines are left out.
//! - The marks of emphasis and code (`**`, `` ` ``) are dropped, and a link is its words: Home shows plain sentences.

/// The joined What's new files of this build.
const TEXT: &str = include_str!(concat!(env!("OUT_DIR"), "/whats_new.md"));

/// The area that is shown only in a program that was built with what it is about.
pub const OF_OPC_UA: &str = "A PLC over OPC UA";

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
    let mut out: Vec<Area> = Vec::new();
    // Whether the lines that follow go on with the last change.
    let mut in_change = false;
    for line in text.lines().map(str::trim_end) {
        if let Some(name) = line.strip_prefix("## ") {
            out.push(Area { name: plain(name), changes: Vec::new() });
            in_change = false;
        } else if let Some(change) = line.strip_prefix("- ") {
            if out.is_empty() {
                out.push(Area { name: String::new(), changes: Vec::new() });
            }
            if let Some(a) = out.last_mut() {
                a.changes.push(change.trim().to_string());
            }
            in_change = true;
        } else if in_change && line.starts_with(' ') {
            if let Some(c) = out.last_mut().and_then(|a| a.changes.last_mut()) {
                c.push(' ');
                c.push_str(line.trim_start());
            }
        } else {
            in_change = false;
        }
    }
    // Once a change is whole: a mark or a link may run over the end of a line.
    out.iter_mut().flat_map(|a| &mut a.changes).for_each(|c| *c = plain(c));
    out.retain(|a| !a.changes.is_empty());
    out
}

/// `text` without its marks, a link as its words.
fn plain(text: &str) -> String {
    let (mut out, mut rest) = (String::new(), text);
    while let Some((before, words, after)) = link(rest) {
        out.push_str(before);
        out.push_str(words);
        rest = after;
    }
    out.push_str(rest);
    out.replace("**", "").replace('`', "").trim().to_string()
}

/// The first `[words](address)` of `text`: what stands before it, its words and what follows it.
fn link(text: &str) -> Option<(&str, &str, &str)> {
    let middle = text.find("](")?;
    let start = text[..middle].rfind('[')?;
    let end = middle + text[middle..].find(')')?;
    Some((&text[..start], &text[start + 1..middle], &text[end + 1..]))
}
