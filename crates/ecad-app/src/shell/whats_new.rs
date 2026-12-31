//! What's new, as Home shows it: the changes of each release (`docs/user/whats-new`, joined by the build), read as areas with
//! one item per change.
//!
//! # Semantics
//! - A `## ` line starts an area; a `- ` line starts one change of the area above it (one before any area belongs to
//!   an area with no name), and the indented lines under it go on with it. A `### ` line starts a part of the area.
//! - An area named in several files of a release is one: first what stands right under its name, then its parts, each once.
//! - An area with no change is left out.

use std::sync::OnceLock;

use crate::shell::help::text::{Block, Kind, blocks};

/// Each release with a file of changes, the newest first: its number and its joined files.
const TEXTS: &[(&str, &str)] = include!(concat!(env!("OUT_DIR"), "/whats_new.rs"));

/// Where the files are, for the links in them.
pub(crate) const FROM: &str = "docs/user/whats-new/release/changes.md";

/// The area that Home shows only in a program that was built with what it is about.
pub(crate) const OF_OPC_UA: &str = "A PLC over OPC UA";

/// One area of a release and its changes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Area {
    /// The area's name (empty for changes before any heading).
    pub name: String,
    pub(crate) blocks: Vec<Block>,
}

impl Area {
    /// Each change, without marks.
    pub fn changes(&self) -> impl Iterator<Item = &str> {
        self.blocks.iter().filter(|b| matches!(b.kind, Kind::Item(..))).map(|b| b.plain.as_str())
    }
}

/// A release and what is new in it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Release {
    pub number: &'static str,
    pub areas: Vec<Area>,
}

/// Every release there are changes of, the newest first.
#[must_use]
pub fn releases() -> &'static [Release] {
    static READ: OnceLock<Vec<Release>> = OnceLock::new();
    READ.get_or_init(|| TEXTS.iter().map(|(number, text)| Release { number, areas: parse(text) }).collect())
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
    // Each area's parts; the first has no heading and is what stands right under the area's name.
    let mut areas: Vec<(String, Vec<Vec<Block>>)> = Vec::new();
    let mut at = (0, 0);
    for block in blocks(text) {
        match block.kind {
            Kind::Heading(2) => {
                let there = areas.iter().position(|(name, _)| *name == block.plain);
                at = (there.unwrap_or(areas.len()), 0);
                if there.is_none() {
                    areas.push((block.plain, vec![Vec::new()]));
                }
                continue;
            }
            _ if areas.is_empty() => areas.push((String::new(), vec![Vec::new()])),
            _ => {}
        }
        let Some((_, parts)) = areas.get_mut(at.0) else { continue };
        if block.kind == Kind::Heading(3) {
            let there = parts.iter().position(|p| p.first() == Some(&block));
            at.1 = there.unwrap_or(parts.len());
            if there.is_none() {
                parts.push(vec![block]);
            }
        } else if let Some(part) = parts.get_mut(at.1) {
            part.push(block);
        }
    }
    let mut out: Vec<Area> = areas.into_iter().map(|(name, parts)| Area { name, blocks: parts.concat() }).collect();
    out.retain(|a| a.changes().next().is_some());
    out
}
