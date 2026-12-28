//! The views kept in the design, each with the shape it was drawn from, so that an unchanged part is exported with the same bytes again.
//!
//! # Semantics
//! - A view is kept as its canonical text in one file of the plugin's data in the design, and its shape in another. The plugin's
//!   document says which there are and which part has which.
//! - Parts of one shape share one view, whichever was drawn first.
//! - A part can have two: what is seen from in front of its face, and its outline from the cabinet's left ([`Seen`]). The shape kept with the second is the
//!   part as it stands, so a part that was turned has another.
//! - What no part uses any more is deleted. A design where nothing was drawn anew is not written to, so it gets no undo step.
//! - One that cannot be read counts as not there, and its part is drawn again.
//!
//! Excludes: comparing two shapes (`shape`).

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::part_view::PartView;
use crate::shape::{Quick, Same, Shape};
use crate::{Error, Host};

/// Most bytes written to or read from one of the plugin's files at once.
const AT_ONCE: usize = 1024 * 1024;

/// Which view of a part.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Seen {
    /// From in front of its face, as it is before its turn.
    Front,
    /// Its outline from the cabinet's left, as it stands.
    FromLeft,
}

/// What the document says of one view.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Entry {
    quick: Quick,
    /// Whether it is an outline because its lines could not be made.
    heavy: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    from_left: bool,
}

impl Entry {
    fn seen(&self) -> Seen {
        if self.from_left { Seen::FromLeft } else { Seen::Front }
    }
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct Index {
    views: BTreeMap<String, Entry>,
    /// The view of each part, by the device's id or the face's word.
    of: BTreeMap<String, String>,
    /// The outline from the left of each device that has one.
    #[serde(default)]
    from_left: BTreeMap<String, String>,
}

impl Index {
    fn of(&self, seen: Seen) -> &BTreeMap<String, String> {
        match seen {
            Seen::Front => &self.of,
            Seen::FromLeft => &self.from_left,
        }
    }
}

/// The views of one run.
pub(crate) struct Kept {
    index: Index,
    shapes: BTreeMap<String, Option<Shape>>,
    views: BTreeMap<String, PartView>,
    fresh: BTreeSet<String>,
    of: BTreeMap<(Seen, String), String>,
    /// Whether one kept without its lines is drawn again.
    retries: bool,
}

/// What is kept of a part.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Found {
    Same(String),
    /// Its view, and the bodies that cannot be compared.
    NotSure(String, Vec<String>),
    Nothing,
}

/// The parts of which only the outline is kept in `document`, as their lines were too many to read, by the device's id or the face's word.
pub(crate) fn too_many_lines(document: &Value) -> BTreeSet<String> {
    let index: Index = serde_json::from_value(document["views"].clone()).unwrap_or_default();
    let is_heavy = |key: &String| index.views.get(key).is_some_and(|e| e.heavy);
    index.of.iter().filter(|(_, key)| is_heavy(key)).map(|(part, _)| part.clone()).collect()
}

/// Forget in `document` which views `part` has, as it is another component now. Whether there was one.
pub(crate) fn forget(document: &mut Value, part: &str) -> bool {
    let mut gone = |of: &str| document["views"][of].as_object_mut().is_some_and(|of| of.remove(part).is_some());
    let (front, side) = (gone("of"), gone("from_left"));
    front || side
}

fn shape_file(key: &str) -> String {
    format!("views/{key}.shape.json")
}

fn view_file(key: &str) -> String {
    format!("views/{key}.view.json")
}

/// The whole of one of the plugin's files in the design, or `None` when it is not there.
fn read(host: &mut dyn Host, name: &str) -> Option<Vec<u8>> {
    let mut all = Vec::new();
    loop {
        let part = host.get_blob(name, all.len() as u64, AT_ONCE as u32).ok()?;
        let ends = part.len() < AT_ONCE;
        all.extend(part);
        if ends {
            return Some(all).filter(|a| !a.is_empty());
        }
    }
}

fn write(host: &mut dyn Host, name: &str, data: &[u8]) -> Result<(), Error> {
    data.chunks(AT_ONCE).enumerate().try_for_each(|(i, part)| host.put_blob(name, part, i > 0))
}

impl Kept {
    /// The views the plugin's `document` names. With `retries` those with too many lines to read count as not there.
    pub(crate) fn open(document: &Value, retries: bool) -> Kept {
        let index = serde_json::from_value(document["views"].clone()).unwrap_or_default();
        Kept { index, shapes: BTreeMap::new(), views: BTreeMap::new(), fresh: BTreeSet::new(), of: BTreeMap::new(), retries }
    }

    fn shape(&mut self, host: &mut dyn Host, key: &str) -> Option<&Shape> {
        let read = || read(host, &shape_file(key)).and_then(|b| serde_json::from_slice(&b).ok());
        self.shapes.entry(key.to_string()).or_insert_with(read).as_ref()
    }

    /// The view kept for `part`, or for another of the same shape.
    pub(crate) fn find(&mut self, host: &mut dyn Host, seen: Seen, part: &str, shape: &Shape) -> Found {
        let quick = shape.quick();
        let own = self.index.of(seen).get(part).cloned();
        let is_like = |k: &String, e: &Entry| e.seen() == seen && e.quick.is_near(&quick) && Some(k) != own.as_ref();
        let others = self.index.views.iter().filter(|(k, e)| is_like(k, e)).map(|(k, _)| k.clone());
        let keys: Vec<String> = own.iter().cloned().chain(others).collect();
        for key in keys {
            if self.retries && self.is_heavy(&key) && !self.is_fresh(&key) {
                continue;
            }
            let Some(kept) = self.shape(host, &key) else { continue };
            match shape.compare(kept) {
                Same::Yes if self.view(host, &key).is_some() => return Found::Same(key),
                // Another part's view is no answer when it is not sure that the two are alike.
                Same::NotSure(bodies) if Some(&key) == own.as_ref() && self.view(host, &key).is_some() => return Found::NotSure(key, bodies),
                _ => {}
            }
        }
        Found::Nothing
    }

    /// Keep `view` of the part of this shape, and its key.
    pub(crate) fn add(&mut self, seen: Seen, shape: Shape, view: PartView, heavy: bool) -> String {
        let from_left = seen == Seen::FromLeft;
        let mut hash = Sha256::new();
        if from_left {
            hash.update("from the left");
        }
        hash.update(shape.to_json().to_string());
        hash.update(view.canonical());
        let key: String = hash.finalize().iter().take(8).map(|b| format!("{b:02x}")).collect();
        self.index.views.insert(key.clone(), Entry { quick: shape.quick(), heavy, from_left });
        self.shapes.insert(key.clone(), Some(shape));
        self.views.insert(key.clone(), view);
        self.fresh.insert(key.clone());
        key
    }

    /// `part` uses the view `key`.
    pub(crate) fn uses(&mut self, seen: Seen, part: &str, key: &str) {
        self.of.insert((seen, part.to_string()), key.to_string());
    }

    pub(crate) fn view(&mut self, host: &mut dyn Host, key: &str) -> Option<&PartView> {
        if !self.views.contains_key(key) {
            let text = read(host, &view_file(key)).and_then(|b| String::from_utf8(b).ok())?;
            self.views.insert(key.to_string(), PartView::kept(&text)?);
        }
        self.views.get(key)
    }

    /// Whether it was drawn in this run.
    pub(crate) fn is_fresh(&self, key: &str) -> bool {
        self.fresh.contains(key)
    }

    pub(crate) fn is_heavy(&self, key: &str) -> bool {
        self.index.views.get(key).is_some_and(|e| e.heavy)
    }

    /// The view each part uses in this run.
    fn used(&self, seen: Seen) -> BTreeMap<String, String> {
        self.of.iter().filter(|((s, _), _)| *s == seen).map(|((_, part), key)| (part.clone(), key.clone())).collect()
    }

    /// Write what is new into the design and into `document`, and say whether anything was.
    ///
    /// # Errors
    /// Whatever SolidCraft refuses.
    pub(crate) fn close(mut self, host: &mut dyn Host, document: &mut Value) -> Result<bool, Error> {
        let used: BTreeSet<&String> = self.of.values().collect();
        let unused: Vec<String> = self.index.views.keys().filter(|k| !used.contains(k)).cloned().collect();
        let written: Vec<&String> = self.fresh.iter().filter(|k| used.contains(k)).collect();
        if unused.iter().all(|k| self.fresh.contains(k))
            && written.is_empty()
            && [Seen::Front, Seen::FromLeft].iter().all(|s| self.used(*s) == *self.index.of(*s))
        {
            return Ok(false);
        }
        for key in written {
            if let (Some(Some(shape)), Some(view)) = (self.shapes.get(key), self.views.get(key)) {
                write(host, &shape_file(key), shape.to_json().to_string().as_bytes())?;
                write(host, &view_file(key), view.canonical().as_bytes())?;
            }
        }
        for key in unused {
            self.index.views.remove(&key);
            for name in [shape_file(&key), view_file(&key)] {
                if !self.fresh.contains(&key) {
                    host.run("storage.delete_blob", &json!({"name": name}))?;
                }
            }
        }
        (self.index.of, self.index.from_left) = (self.used(Seen::Front), self.used(Seen::FromLeft));
        document["views"] = serde_json::to_value(&self.index).unwrap_or_default();
        Ok(true)
    }
}
