//! The temporary drawing in which each part's view is made, between a checkpoint of the design and its restore.
//!
//! # Semantics
//! - [`Studio::open`] remembers the design, moves what the caller asks (a door is shut) and makes a drawing. Each view is drawn,
//!   written by SolidCraft to one file in the exchange folder, read, and undone by going back. [`Studio::close`] goes back to the
//!   design as it was: its parts, its undo and redo steps and the person's drawings. A run that fails or is stopped is undone by
//!   SolidCraft, with the same result.
//! - The view goes by a file because a reply of over 1 MiB ends the run. A plugin reads a file of over 1 MiB only through a folder
//!   the person named for that run; without one such a part has no lines and is **too heavy**.
//! - A plugin cannot delete that file, so it always has the one name and is emptied at the end. After a run SolidCraft stopped by
//!   itself it keeps the last part drawn until the next.
//!
//! Excludes: which bodies are drawn and whether a part needs drawing (`export`).

use serde_json::{Value, json};

use crate::block::Block;
use crate::design::{self, World};
use crate::entries::{GRANT, granted};
use crate::facing::{Flat, Pose};
use crate::part_view::{Line, Mm, Region};
use crate::picture::{self, Picture};
use crate::silhouette::{self, Rows};
use crate::waiting::REINSTALL;
use crate::{Error, Host};

/// The sheet's name in the temporary drawing.
const SHEET: &str = "ECAD Panel";
/// Largest file read at once.
const PIECE_BYTES: u64 = 1024 * 1024;
/// Largest view read in pieces: past it a view is over the panel drawing file's limits anyway.
const MOST_BYTES: u64 = 16 * 1024 * 1024;
/// Paper kept round a part, and the smallest sheet's side, in millimetres.
const PAPER_MM: f64 = 200.0;
const MIN_SHEET_MM: f64 = 1200.0;
/// The most rows of a silhouette, and the most columns asked for.
const ROWS: f64 = 1024.0;
const COLUMNS: f64 = 2048.0;
/// How far a witness looks from the side: 1 in 1000, not along either axis.
const ASIDE: [f64; 2] = [0.0007, 0.001];

/// A placement to move before anything is drawn: the ids of the occurrences down to it, and a turn about an upright line through
/// `about` (x and y), in radians.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Swing {
    pub(crate) path: Vec<Value>,
    pub(crate) about: Mm,
    pub(crate) angle: f64,
}

/// What to draw of one part.
pub(crate) struct Subject<'a> {
    pub(crate) pose: &'a Pose,
    /// What `drawing.view.base` draws: its `source`, `hide` and `hide_bodies`.
    pub(crate) draws: Value,
    /// The bodies drawn, by their names in the design, and the box round them on the face.
    pub(crate) bodies: Vec<String>,
    pub(crate) flat: Flat,
    /// The bodies to cut off behind their face, each as the box to take away.
    pub(crate) cuts: Vec<Block>,
}

/// One part as drawn, on its own box before the turn.
pub(crate) struct Drawn {
    /// Empty when SolidCraft could not say what the part covers.
    pub(crate) outline: Vec<Region>,
    /// `None` when they could not be made or read.
    pub(crate) lines: Option<Vec<Line>>,
    /// Whether a body that passes through its face could not be cut and is drawn whole.
    pub(crate) uncut: bool,
}

pub(crate) struct Studio {
    first: Value,
    base: Value,
    file: String,
    /// The parameter that names the exchange folder, when the person gave it for this run.
    folder: Option<&'static str>,
    used: bool,
}

fn checkpoint(host: &mut dyn Host) -> Result<Value, Error> {
    Ok(host.run("edit.checkpoint", &json!({"internal": true}))?["checkpoint"].take())
}

fn go_back(host: &mut dyn Host, to: &Value, keep: bool) -> Result<(), Error> {
    host.run("edit.restore_checkpoint", &json!({"checkpoint": to, "keep": keep})).map(|_| ())
}

fn pair(v: &Value) -> Option<Mm> {
    Some([v[0].as_f64()?, v[1].as_f64()?])
}

impl Swing {
    fn matrix(&self) -> Value {
        let ((s, c), [x, y]) = (self.angle.sin_cos(), self.about);
        json!([[c, -s, 0.0, x - c * x + s * y], [s, c, 0.0, y - s * x - c * y], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]])
    }
}

impl Studio {
    /// Remember the design and make the drawing. `file` is the one the views go through, from the exchange folder's root.
    ///
    /// # Errors
    /// Whatever a command refuses.
    pub(crate) fn open(host: &mut dyn Host, file: String, folder: Option<&'static str>) -> Result<Studio, Error> {
        let first = checkpoint(host)?;
        Ok(Studio { base: first.clone(), first, file, folder, used: false })
    }

    /// Move the parts `swings` names, for the run only, and measure their `bodies` anew.
    ///
    /// # Errors
    /// Whatever a command refuses.
    pub(crate) fn swing(&self, host: &mut dyn Host, swings: &[Swing], bodies: &[String]) -> Result<World, Error> {
        for s in swings {
            let args = json!({"occurrence": s.path.last(), "path": s.path, "space": "world", "matrix": s.matrix(), "move_grounded": true});
            host.run("occurrence.move", &args)?;
        }
        design::measure(host, Some(bodies))
    }

    /// The drawing, on a sheet that takes a part `largest` millimetres wide or high.
    ///
    /// # Errors
    /// Whatever a command refuses.
    pub(crate) fn sheet(&mut self, host: &mut dyn Host, largest: f64) -> Result<(), Error> {
        let side = (largest + PAPER_MM).max(MIN_SHEET_MM).ceil();
        host.run(
            "drawing.create",
            &json!({"name": SHEET, "omit_first_sheet_title_block": true, "first_sheet_name": SHEET, "first_sheet_paper": {"size": {"custom": {"sides_mm": [side, side]}}}}),
        )?;
        self.base = checkpoint(host)?;
        Ok(())
    }

    /// Draw one part.
    ///
    /// # Errors
    /// Whatever ends the run; a part SolidCraft cannot draw has no lines instead.
    pub(crate) fn draw(&mut self, host: &mut dyn Host, s: &Subject) -> Result<Drawn, Error> {
        let (mut flat, mut uncut, mut here) = (s.flat, false, self.base.clone());
        if !s.cuts.is_empty() {
            for b in &s.cuts {
                let [x, y, z] = b.size();
                let cut = json!({"operation": "cut", "targets": [b.name], "corner": b.min, "length": x, "width": y, "height": z});
                match host.run("solid.box", &cut) {
                    Err(Error::Command { .. }) => uncut = true,
                    r => r.map(|_| ())?,
                }
            }
            let world = design::measure(host, Some(&s.bodies))?;
            flat = Block::around("drawn", world.values().map(|m| &m.block)).map_or(flat, |b| s.pose.side.flat_box(&b));
            here = checkpoint(host)?;
        }
        let front = self.view(host, s, &flat, [0.0, 0.0], &here)?;
        let lines = match &front {
            None => None,
            Some(f) => Some(match f.sure_lines() {
                Some(lines) => lines,
                None => {
                    let mut witnesses = Vec::new();
                    for way in [1.0, -1.0] {
                        witnesses.extend(self.view(host, s, &flat, ASIDE.map(|a| way * a), &here)?);
                    }
                    f.lines(&witnesses)
                }
            }),
        };
        let curves = front.as_ref().map(Picture::curves).unwrap_or_default();
        let outline = outline(host, &s.bodies, s.pose, &flat, curves)?;
        if !s.cuts.is_empty() {
            go_back(host, &self.base, true)?;
        }
        Ok(Drawn { outline, lines, uncut })
    }

    /// The lines of one view, looking `aside` from straight on; `None` when it cannot be made or read.
    fn view(&mut self, host: &mut dyn Host, s: &Subject, flat: &Flat, aside: Mm, here: &Value) -> Result<Option<Picture>, Error> {
        let [right, up, out] = s.pose.side.axes();
        let along = [0, 1, 2].map(|k| aside[0] * right[k] + aside[1] * up[k] - out[k]);
        let mut args = json!({"sheet": SHEET, "view": {"direction": along, "up": up}, "scale": "1:1", "visual_style": "visible"});
        if let (Value::Object(args), Value::Object(draws)) = (&mut args, &s.draws) {
            args.extend(draws.clone());
        }
        let boundary = match host.run("drawing.view.base", &args) {
            Err(Error::Command { .. }) => {
                go_back(host, here, true)?;
                return Ok(None);
            }
            made => made?["boundary_mm"].take(),
        };
        let exported = self.export(host)?;
        let text = self.text(host, exported)?;
        go_back(host, here, true)?;
        let (Some(text), Some(low), Some(high)) = (text, pair(&boundary["min"]), pair(&boundary["max"])) else { return Ok(None) };
        // The view's middle is the middle of what it shows.
        let shown = flat.centre();
        let shift = [0, 1].map(|k| shown[k] - (low[k] + high[k]) / 2.0);
        let place = |p: Mm| s.pose.on_part([p[0] + shift[0], p[1] + shift[1]]);
        Ok(picture::read(&text, &place, -f64::from(s.pose.turn).to_radians()).ok().map(Picture::of))
    }

    /// Write the sheet to the file, and its size in bytes.
    fn export(&mut self, host: &mut dyn Host) -> Result<u64, Error> {
        let path = format!("grant:{GRANT}/{}", self.file);
        let made = host.run("drawing.export", &json!({"sheet": SHEET, "format": "svg", "path": path})).map_err(|e| match e {
            Error::Permission(s) => Error::Permission(format!(
                "{s}: SolidCraft writes each view to a file, so both its `file` commands and the folder `{GRANT}` (read and write) have to be approved: {REINSTALL}"
            )),
            other => other,
        })?;
        self.used = true;
        made["bytes"].as_u64().ok_or_else(|| Error::command("drawing.export", "its reply gives no size"))
    }

    /// What the file holds, or `None` when it is too large to read.
    fn text(&self, host: &mut dyn Host, bytes: u64) -> Result<Option<String>, Error> {
        if bytes <= PIECE_BYTES {
            let read = granted(host.read_file(GRANT, &self.file), None)?;
            return Ok(String::from_utf8(read).ok());
        }
        let Some(folder) = self.folder.filter(|_| bytes <= MOST_BYTES) else { return Ok(None) };
        let mut all = Vec::new();
        while (all.len() as u64) < bytes {
            let piece = host.read_piece(folder, &self.file, all.len() as u64, PIECE_BYTES as u32)?;
            if piece.is_empty() {
                break;
            }
            all.extend(piece);
        }
        Ok(String::from_utf8(all).ok())
    }

    /// Go back to the design as it was and empty the file.
    ///
    /// # Errors
    /// Whatever SolidCraft refuses.
    pub(crate) fn close(self, host: &mut dyn Host) -> Result<(), Error> {
        go_back(host, &self.first, false)?;
        if self.used { host.write_file(GRANT, &self.file, b"") } else { Ok(()) }
    }

    /// Leave no part's lines in the file when the run is given up: what a plugin writes is dropped then, and what SolidCraft
    /// exports is not, so an empty sheet goes over it.
    pub(crate) fn give_up(mut self, host: &mut dyn Host) {
        if self.used && go_back(host, &self.base, true).is_ok() {
            // The run has failed already, whatever becomes of this.
            let _ = self.export(host);
        }
    }
}

/// What `bodies` cover as one looks at the side of `pose`, in its box before the turn: traced from their silhouette, on the lines `curves` where there are any.
/// `flat` is the box round them. Empty when SolidCraft cannot say.
///
/// # Errors
/// Whatever ends the run.
pub(crate) fn outline(host: &mut dyn Host, bodies: &[String], pose: &Pose, flat: &Flat, curves: &[picture::Curve]) -> Result<Vec<Region>, Error> {
    let [w, h, _] = flat.size();
    // SolidCraft's named views are the design's, and one of them may have the side lying down.
    let (view, is_level) = host.frame().view(pose.side);
    let (across, high) = if is_level { (w, h) } else { (h, w) };
    let rows = (COLUMNS * high / across.max(1e-6)).clamp(16.0, ROWS).round() as u64;
    let seen = match host.run("inspect.silhouette", &json!({"bodies": bodies, "view": view, "rows": rows})) {
        Err(Error::Command { .. }) => return Ok(Vec::new()),
        seen => seen?,
    };
    let mask: Rows = serde_json::from_value(seen["mask"].clone()).unwrap_or_default();
    let axis = |v: &Value| Some([v[0].as_f64()?, v[1].as_f64()?, v[2].as_f64()?]);
    let (Some(low), Some(high), Some(right), Some(up)) =
        (pair(&seen["box_mm"][0]), pair(&seen["box_mm"][1]), axis(&seen["right"]), axis(&seen["up"]))
    else {
        return Ok(Vec::new());
    };
    let pixel = (high[1] - low[1]) / mask.len().max(1) as f64;
    let place = |p: Mm| {
        let (r, u) = (low[0] + p[0] * pixel, high[1] - p[1] * pixel);
        let [x, y, _] = pose.side.flat([0, 1, 2].map(|k| r * right[k] + u * up[k]));
        // The outermost pixels end up to one short of the part or past it, which one the view's own up decides. Where the part ends is known.
        let ends = |v: f64, k: usize| [flat.min[k], flat.max[k]].into_iter().find(|end| (v - end).abs() < pixel).unwrap_or(v);
        pose.on_part([ends(x, 0), ends(y, 1)])
    };
    Ok(silhouette::regions(&mask, &place, pixel, curves))
}
