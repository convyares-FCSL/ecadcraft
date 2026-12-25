//! The drawing kept in the design: found again by its id, made only when it is not there, and changed only where the
//! plugin itself put something.
//!
//! # Semantics
//! - The first run makes the drawing, its sheet and its views; every later run opens it by the id kept in the design's
//!   plugin data, whatever it is called by then. A drawing or sheet the person deleted is made again. Nothing here
//!   deletes a drawing or a view.
//! - Of what is on the sheet, the plugin changes only its own: what a view of its own draws, when the parts on that face
//!   changed, and its own notes. Where a view stands, its scale, its style, what else is hidden in it and everything else
//!   are the person's.
//! - A view of the plugin's that the person deleted stays deleted, and so does its title.
//! - The titles and tags are notes tied to their view, so they go with it. The tags are written anew each time, where
//!   ECAD draws them. A title stays where the person moved it, and follows its view's lower edge otherwise.
//!
//! Excludes: what the views show (`outline`, `design`) and the map (`drawing_map`).

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Value, json};

use crate::dxf_tags::Tag;
use crate::projection::ViewFrame;
use crate::{Error, Host};

/// Paper positions nearer than this are the same, in millimetres.
const SAME_MM: f64 = 0.01;

/// One of the plugin's views, as kept in the design.
#[derive(Debug, Clone)]
struct KeptView {
    view: Value,
    /// What it was last made to draw.
    draws: Value,
    title: Option<KeptTitle>,
}

/// A view's title as kept: its note, where the plugin put it from the view's middle, and whether the person moved it.
#[derive(Debug, Clone)]
struct KeptTitle {
    note: Value,
    at: [f64; 2],
    moved: bool,
}

/// The open drawing's sheet and what the plugin has on it.
#[derive(Debug, Clone)]
pub(crate) struct Page {
    pub(crate) name: String,
    pub(crate) sheet: Value,
    pub(crate) size: [f64; 2],
    /// Whether this run made it, and whether one made before was gone.
    pub(crate) new: bool,
    pub(crate) remade: bool,
    drawing: Value,
    views: BTreeMap<String, KeptView>,
    tags: Vec<Value>,
    /// The views and notes on the sheet now.
    there: BTreeSet<String>,
    /// Whether the sheet holds anything the plugin did not put there.
    pub(crate) has_more: bool,
}

/// Where one of the plugin's views stands.
#[derive(Debug, Clone)]
pub(crate) struct Stands {
    pub(crate) view: Value,
    pub(crate) frame: ViewFrame,
    pub(crate) scale_text: String,
}

fn point(v: &Value) -> Option<[f64; 2]> {
    Some([v.get(0)?.as_f64()?, v.get(1)?.as_f64()?])
}

fn key(id: &Value) -> String {
    id.to_string()
}

fn ids(v: &Value) -> impl Iterator<Item = &Value> {
    v.as_array().into_iter().flatten()
}

impl Page {
    /// The drawing kept as `saved`, opened, or a new one called `name` on `paper`.
    ///
    /// # Errors
    /// `command-failed` when a sheet's size is missing; whatever a command refuses.
    pub(crate) fn open(host: &mut dyn Host, saved: &Value, name: &str, paper: &str) -> Result<Page, Error> {
        let list = host.run("drawing.list", &json!({}))?;
        let was_made = saved.is_object();
        if was_made && ids(&list["drawings"]).any(|d| d["id"] == saved["drawing"]) {
            let open = host.run("drawing.open", &json!({"drawing": saved["drawing"]}))?;
            if let Some(sheet) = ids(&open["sheets"]).find(|s| s["id"] == saved["sheet"]) {
                return Page::kept(&open, sheet, saved);
            }
        }
        let made = host.run(
            "drawing.create",
            &json!({"name": name, "omit_first_sheet_title_block": true, "first_sheet_name": name,
                    "first_sheet_paper": {"size": {"standard": paper}, "orientation": "landscape"}}),
        )?;
        let sheet = &made["sheets"][0];
        Ok(Page {
            name: name.to_string(),
            sheet: sheet["id"].clone(),
            size: size_of(sheet, "drawing.create")?,
            new: true,
            remade: was_made,
            drawing: made["id"].clone(),
            views: BTreeMap::new(),
            tags: Vec::new(),
            there: BTreeSet::new(),
            has_more: false,
        })
    }

    fn kept(open: &Value, sheet: &Value, saved: &Value) -> Result<Page, Error> {
        let mut views = BTreeMap::new();
        for (word, v) in saved["views"].as_object().into_iter().flatten() {
            let title = point(&v["title"]["at"]).map(|at| KeptTitle { note: v["title"]["note"].clone(), at, moved: v["title"]["moved"] == true });
            views.insert(word.clone(), KeptView { view: v["view"].clone(), draws: v["draws"].clone(), title });
        }
        let tags: Vec<Value> = ids(&saved["tags"]).cloned().collect();
        let mut ours: BTreeSet<String> = tags.iter().map(key).collect();
        ours.extend(views.values().flat_map(|v| [Some(key(&v.view)), v.title.as_ref().map(|t| key(&t.note))]).flatten());
        let mut there: BTreeSet<String> = ids(&sheet["notes"]).map(key).collect();
        let holds = |v: &Value, what: &[&str]| what.iter().any(|k| ids(&v[*k]).next().is_some());
        let mut has_more =
            !sheet["title_block"].is_null() || holds(sheet, &["tables", "images", "revision_tags"]) || holds(open, &["placed_symbols"]);
        for v in ids(&sheet["views"]) {
            there.insert(key(&v["id"]));
            there.extend(ids(&v["notes"]).map(key));
            has_more |= holds(v, &["dimensions", "balloons"]);
        }
        has_more |= !there.is_subset(&ours);
        Ok(Page {
            name: open["name"].as_str().unwrap_or_default().to_string(),
            sheet: sheet["id"].clone(),
            size: size_of(sheet, "drawing.open")?,
            new: false,
            remade: false,
            drawing: saved["drawing"].clone(),
            views,
            tags,
            there,
            has_more,
        })
    }

    pub(crate) fn to_json(&self) -> Value {
        let view = |v: &KeptView| {
            let title = v.title.as_ref().map(|t| json!({"note": t.note, "at": t.at, "moved": t.moved}));
            json!({"view": v.view, "draws": v.draws, "title": title})
        };
        let views: serde_json::Map<String, Value> = self.views.iter().map(|(k, v)| (k.clone(), view(v))).collect();
        json!({"drawing": self.drawing, "sheet": self.sheet, "views": views, "tags": self.tags})
    }

    /// Whether the person deleted the plugin's view `word`.
    pub(crate) fn deleted(&self, word: &str) -> bool {
        self.views.get(word).is_some_and(|v| !self.there.contains(&key(&v.view)))
    }

    /// Whether the sheet has the plugin's view `word` from an earlier run.
    pub(crate) fn holds(&self, word: &str) -> bool {
        self.views.contains_key(word) && !self.deleted(word)
    }

    /// Whether view `word` has yet to be made, or drew something else before.
    pub(crate) fn needs(&self, word: &str, draws: &Value) -> bool {
        !self.deleted(word) && self.views.get(word).is_none_or(|v| v.draws != *draws)
    }

    /// The view `word` drawing `draws`, made with `place` when the sheet has never had it, and where it stands.
    ///
    /// # Errors
    /// Whatever a command refuses.
    pub(crate) fn view(&mut self, host: &mut dyn Host, word: &str, draws: Value, place: &Value) -> Result<Stands, Error> {
        let view = match self.views.get_mut(word) {
            Some(v) => {
                if v.draws != draws {
                    // Settings that are not given stay as they are. What the plugin and the person leave out share one list.
                    let now = host.run("drawing.view.inspect", &json!({"view": v.view}))?;
                    let mut set = draws.clone();
                    for what in ["hide", "hide_bodies"] {
                        set[what] = left_out(&now["settings"][what]["set"], &v.draws, &draws, what);
                    }
                    host.run("drawing.view.edit", &json!({"view": v.view, "set": set}))?;
                    v.draws = draws;
                }
                v.view.clone()
            }
            None => {
                let mut args = json!({"sheet": self.sheet, "view": "front"});
                merge(&mut args, place);
                merge(&mut args, &draws);
                let made = host.run("drawing.view.base", &args)?;
                let view = made.get("view").cloned().ok_or_else(|| Error::command("drawing.view.base", "its reply names no view"))?;
                self.there.insert(key(&view));
                self.views.insert(word.to_string(), KeptView { view: view.clone(), draws, title: None });
                view
            }
        };
        let reply = host.run("drawing.view.inspect", &json!({"view": view}))?;
        let scale_text = reply["settings"]["scale"]["value"].as_str().unwrap_or("its own scale").to_string();
        Ok(Stands { view, frame: ViewFrame::from_inspect(&reply)?, scale_text })
    }

    /// The title of view `word` as it is to stand now, or `None` when the person deleted it: `wanted`, or where the
    /// person moved it to and in their words.
    ///
    /// # Errors
    /// Whatever a command refuses.
    pub(crate) fn title(&mut self, host: &mut dyn Host, word: &str, stands: &Stands, wanted: Tag) -> Result<Option<Tag>, Error> {
        let Some(kept) = self.views.get_mut(word).and_then(|v| v.title.as_mut()) else { return Ok(Some(wanted)) };
        if !self.there.contains(&key(&kept.note)) {
            return Ok(None);
        }
        let reply = host.run("drawing.note.inspect", &json!({"note": kept.note}))?;
        let record = &reply["record"];
        let mut t = wanted;
        if let Some(text) = reply["text"].as_str().filter(|s| !s.trim().is_empty()) {
            t.text = text.to_string();
        }
        if let Some(h) = record["cap_mm"].as_f64() {
            t.height = h;
        }
        let at = point(&record["at"]).unwrap_or(kept.at);
        kept.moved |= !same(at, kept.at);
        if kept.moved {
            let middle = stands.frame.middle();
            t.at = [middle[0] + at[0], middle[1] + at[1]];
        }
        Ok(Some(t))
    }

    /// Take the plugin's tags off the sheet, and its titles when `titles`, before an export that has them otherwise.
    ///
    /// # Errors
    /// Whatever a command refuses.
    pub(crate) fn lift(&mut self, host: &mut dyn Host, titles: bool) -> Result<(), Error> {
        let of_titles = self.views.values().filter(|_| titles).filter_map(|v| v.title.as_ref()).map(|t| &t.note);
        let notes: Vec<Value> = self.tags.iter().chain(of_titles).filter(|n| self.there.contains(&key(n))).cloned().collect();
        for n in notes {
            host.run("drawing.note.delete", &json!({"note": n}))?;
            self.there.remove(&key(&n));
        }
        self.tags.clear();
        Ok(())
    }

    /// Put view `word`'s title on the sheet as `t`: the note there is moved, one taken off or never made is added.
    ///
    /// # Errors
    /// Whatever a command refuses.
    pub(crate) fn put_title(&mut self, host: &mut dyn Host, word: &str, stands: &Stands, t: &Tag) -> Result<(), Error> {
        let at = from_middle(stands, t);
        let kept = self.views.get(word).and_then(|v| v.title.clone());
        let moved = kept.as_ref().is_some_and(|k| k.moved);
        let note = match kept.filter(|k| self.there.contains(&key(&k.note))) {
            Some(k) => {
                if !moved && !same(at, k.at) {
                    host.run("drawing.note.edit", &json!({"note": k.note, "set": {"at": at}}))?;
                }
                k.note
            }
            None => self.note(host, stands, t)?,
        };
        if let Some(v) = self.views.get_mut(word) {
            v.title = Some(KeptTitle { note, at, moved });
        }
        Ok(())
    }

    /// Write `t` on the sheet as a tag of the view that `stands`.
    ///
    /// # Errors
    /// Whatever a command refuses.
    pub(crate) fn put_tag(&mut self, host: &mut dyn Host, stands: &Stands, t: &Tag) -> Result<(), Error> {
        let note = self.note(host, stands, t)?;
        self.tags.push(note);
        Ok(())
    }

    fn note(&mut self, host: &mut dyn Host, stands: &Stands, t: &Tag) -> Result<Value, Error> {
        let args = json!({"anchor": {"view": stands.view}, "at": from_middle(stands, t), "content": t.text, "cap_mm": t.height, "align": "centre"});
        let note = host.run("drawing.note.add", &args)?.get("note").cloned();
        let note = note.ok_or_else(|| Error::command("drawing.note.add", "its reply names no note"))?;
        self.there.insert(key(&note));
        Ok(note)
    }
}

fn same(a: [f64; 2], b: [f64; 2]) -> bool {
    (0..2).all(|k| (a[k] - b[k]).abs() <= SAME_MM)
}

/// Where `t` is from the middle of its view, as SolidCraft keeps a note tied to one.
fn from_middle(stands: &Stands, t: &Tag) -> [f64; 2] {
    let middle = stands.frame.middle();
    [t.at[0] - middle[0], t.at[1] - middle[1]]
}

/// What a view is to leave out (`what`: `hide` or `hide_bodies`): the plugin's own list in `draws`, and of the list there
/// `now` what the plugin did not put there `before`, where the view still draws the part it is in.
fn left_out(now: &Value, before: &Value, draws: &Value, what: &str) -> Value {
    let drawn = |entry: &Value| {
        let path = entry.get("path").unwrap_or(entry).as_array().map(Vec::as_slice).unwrap_or_default();
        ids(&draws["source"]["occurrences"]).filter_map(Value::as_array).any(|part| path.starts_with(part))
    };
    let mut out: Vec<&Value> = ids(&draws[what]).collect();
    for entry in ids(now).filter(|e| !ids(&before[what]).any(|b| b == *e) && drawn(e)) {
        if !out.contains(&entry) {
            out.push(entry);
        }
    }
    if out.is_empty() { Value::Null } else { json!(out) }
}

fn merge(into: &mut Value, from: &Value) {
    for (k, v) in from.as_object().into_iter().flatten() {
        into[k] = v.clone();
    }
}

fn size_of(sheet: &Value, command: &str) -> Result<[f64; 2], Error> {
    let size = point(&sheet["size_mm"]).filter(|s| s[0] > 0.0 && s[1] > 0.0);
    size.ok_or_else(|| Error::command(command, "its reply has no sheet size"))
}
