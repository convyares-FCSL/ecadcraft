//! The seam between the cabinet's directions, in which the plugin works, and the design's, in which SolidCraft does.
//!
//! # Semantics
//! - Every command of a run goes through a [`Seam`]. What SolidCraft says of places, boxes and directions is turned into the cabinet's ([`Frame`]), and
//!   what it is told back into the design's.
//! - Two things pass as SolidCraft has them, and whoever takes them apart turns them: a long reply read as text ([`Host::run_text`]), and what a person
//!   picked in a form. So does the turn of a placement in `component.list`, which is one of the placement it lies in.
//! - The entries in [`READS`] read the design's Front and Top when they start. The others go by what was read last while this design is open, or
//!   else by what its record holds, so they are out of date when a person has set another since.
//! - A view that SolidCraft turned to tells both too, so a click on a row that turns it is right at once (`go`).
//! - The record is written with them, by a run that writes it anyway: to write it for them alone would be an undo step.
//!
//! Excludes: reading them (`front`).

use serde_json::{Value, json};

use crate::front::{self, Frame, Known};
use crate::list::Lists;
use crate::panels::Shown;
use crate::{Error, Host};

/// The entries that read Front and Top. The others run at each click, and SolidCraft works the design out again for a reading.
const READS: [&str; 9] =
    ["import", "import-text", "import-refresh", "refresh", "export", "export-with", "auto-locate", "auto-locate-with", "make-box"];
/// Where the plugin's document keeps them.
const KEY: &str = "front";

pub(crate) struct Seam<'a> {
    host: &'a mut dyn Host,
    known: Known,
    frame: Frame,
}

fn three(v: &Value) -> Option<[f64; 3]> {
    Some([v[0].as_f64()?, v[1].as_f64()?, v[2].as_f64()?])
}

/// Put in place of the point or direction at `v`, if there is one, what `turn` makes of it.
fn turn(v: Option<&mut Value>, turn: impl Fn([f64; 3]) -> [f64; 3]) {
    if let Some(v) = v
        && let Some(p) = three(v)
    {
        *v = json!(turn(p));
    }
}

impl<'a> Seam<'a> {
    /// The seam for a run of `entry`.
    ///
    /// # Errors
    /// As [`front::read`].
    pub(crate) fn of(host: &'a mut dyn Host, entry: &str) -> Result<Seam<'a>, Error> {
        let known = Known::kept(host)?;
        let mut seam = Seam { frame: known.frame(), known, host };
        if READS.contains(&entry) {
            let own = front::read(seam.host)?;
            seam.learn(Known { own: Some(own), ..seam.known.clone() })?;
        }
        Ok(seam)
    }

    fn learn(&mut self, now: Known) -> Result<(), Error> {
        if now != self.known {
            now.keep(self.host)?;
            self.frame = now.frame();
            self.known = now;
        }
        Ok(())
    }

    /// `args` of `command` in the design's directions.
    fn outward(&self, command: &str, args: &Value) -> Value {
        let mut args = args.clone();
        let out = |p| self.frame.to_design(p);
        match command {
            "solid.box" => {
                let size = ["length", "width", "height"].map(|k| args[k].as_f64().unwrap_or(0.0));
                if let Some(low) = three(&args["corner"]) {
                    let (min, max) = self.frame.corners(low, [0, 1, 2].map(|k| low[k] + size[k]), true);
                    // The sides as they were given, not worked out again.
                    let sides = out(size).map(f64::abs);
                    args["corner"] = json!(min);
                    for (k, (key, side)) in ["length", "width", "height"].into_iter().zip(sides).enumerate() {
                        args[key] = json!(if side > 0.0 { side } else { max[k] - min[k] });
                    }
                }
            }
            "occurrence.move" => {
                turn(args.get_mut("translate"), out);
                if let Some(matrix) = args.get("matrix").cloned() {
                    args["matrix"] = self.matrix(&matrix);
                }
            }
            "joint.create" => {
                for side in ["a", "b"] {
                    for key in ["point", "z", "x"] {
                        turn(args.get_mut(side).and_then(|s| s.get_mut(key)), out);
                    }
                }
            }
            "drawing.view.base" => {
                for key in ["direction", "up"] {
                    turn(args.get_mut("view").and_then(|v| v.get_mut(key)), out);
                }
            }
            "view.apply" => {
                for key in ["eye", "target", "up"] {
                    turn(args.get_mut("camera").and_then(|c| c.get_mut(key)), out);
                }
            }
            "note.add" | "note.update" => turn(args.get_mut("anchor"), out),
            _ => {}
        }
        args
    }

    /// The move `matrix` of the cabinet as one of the design: four rows of four.
    fn matrix(&self, matrix: &Value) -> Value {
        let at = |r: usize, k: usize| matrix[r][k].as_f64().unwrap_or(0.0);
        let moved = |p: [f64; 3], by: f64| [0, 1, 2].map(|r| at(r, 0) * p[0] + at(r, 1) * p[1] + at(r, 2) * p[2] + by * at(r, 3));
        let axes = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        let [x, y, z] = axes.map(|a| self.frame.to_design(moved(self.frame.to_cabinet(a), 0.0)));
        let to = self.frame.to_design(moved([0.0; 3], 1.0));
        let row = |k: usize| [x[k], y[k], z[k], to[k]];
        json!([row(0), row(1), row(2), [0.0, 0.0, 0.0, 1.0]])
    }

    /// The `reply` of `command` in the cabinet's directions.
    fn inward(&self, command: &str, reply: &mut Value) {
        let within = |p| self.frame.to_cabinet(p);
        let mut each = |list: &str, keys: &[&str]| {
            for item in reply.get_mut(list).and_then(Value::as_array_mut).into_iter().flatten() {
                for key in keys {
                    turn(item.get_mut(*key), within);
                }
            }
        };
        match command {
            "inspect.measure" => {
                each("bodies", &["center_of_mass"]);
                for body in reply.get_mut("bodies").and_then(Value::as_array_mut).into_iter().flatten() {
                    if let (Some(min), Some(max)) = (three(&body["bbox"]["min"]), three(&body["bbox"]["max"])) {
                        let (min, max) = self.frame.corners(min, max, false);
                        (body["bbox"]["min"], body["bbox"]["max"]) = (json!(min), json!(max));
                    }
                }
            }
            "model.faces" => each("faces", &["centroid", "plane_normal"]),
            "note.list" => each("notes", &["anchor"]),
            "inspect.silhouette" => {
                for key in ["right", "up"] {
                    turn(reply.get_mut(key), within);
                }
            }
            _ => {}
        }
    }
}

impl Host for Seam<'_> {
    fn run(&mut self, command: &str, args: &Value) -> Result<Value, Error> {
        // With SolidCraft's own Front and Top there is nothing to turn.
        let is_turned = self.frame != Frame::default();
        let mut args = if is_turned { self.outward(command, args) } else { args.clone() };
        if command == "storage.set"
            && let Some(own) = &self.known.own
            && let Some(document) = args["document"].as_object_mut()
        {
            if own.is_null() {
                document.remove(KEY)
            } else {
                document.insert(KEY.into(), own.clone())
            };
        }
        let mut reply = self.host.run(command, &args)?;
        if is_turned {
            self.inward(command, &mut reply);
        }
        match command {
            "storage.get" if self.known.own.is_none() => {
                // What another day's run read. It is not kept as read now.
                let own = reply["document"][KEY].clone();
                self.frame = Known { own: Some(own), ..self.known.clone() }.frame();
            }
            "view.apply" if reply["camera"].is_object() => {
                let camera = &reply["camera"];
                self.learn(Known { own: Some(camera["frame"].clone()), is_y_up: camera["up"] == "y" })?;
            }
            _ => {}
        }
        Ok(reply)
    }

    fn run_text(&mut self, command: &str, args: &Value) -> Result<String, Error> {
        self.host.run_text(command, args)
    }

    fn frame(&self) -> Frame {
        self.frame
    }

    fn read_file(&mut self, grant: &str, path: &str) -> Result<Vec<u8>, Error> {
        self.host.read_file(grant, path)
    }

    fn write_file(&mut self, grant: &str, path: &str, data: &[u8]) -> Result<(), Error> {
        self.host.write_file(grant, path, data)
    }

    fn read_piece(&mut self, field: &str, path: &str, offset: u64, len: u32) -> Result<Vec<u8>, Error> {
        self.host.read_piece(field, path, offset, len)
    }

    fn put_blob(&mut self, name: &str, data: &[u8], append: bool) -> Result<(), Error> {
        self.host.put_blob(name, data, append)
    }

    fn get_blob(&mut self, name: &str, offset: u64, len: u32) -> Result<Vec<u8>, Error> {
        self.host.get_blob(name, offset, len)
    }

    fn progress(&mut self, fraction: f32, message: &str) {
        self.host.progress(fraction, message);
    }

    fn say(&mut self, message: &str) {
        self.host.say(message);
    }

    fn show(&mut self, lists: &Lists) {
        self.host.show(lists);
    }

    fn show_panel(&mut self, panel: &str, is_shown: bool) -> Result<(), Error> {
        self.host.show_panel(panel, is_shown)
    }

    fn fill_messages(&mut self, message: &str) {
        self.host.fill_messages(message);
    }

    fn keep_panels_shown(&mut self, shown: Shown) -> Result<(), Error> {
        self.host.keep_panels_shown(shown)
    }

    fn panels_shown(&mut self) -> Result<Shown, Error> {
        self.host.panels_shown()
    }

    fn remember(&mut self, value: &Value) -> Result<(), Error> {
        self.host.remember(value)
    }

    fn remembered(&mut self) -> Result<Option<Value>, Error> {
        self.host.remembered()
    }

    fn keep_known_view(&mut self, value: &Value) -> Result<(), Error> {
        self.host.keep_known_view(value)
    }

    fn known_view(&mut self) -> Result<Option<Value>, Error> {
        self.host.known_view()
    }

    fn keep_seats(&mut self, seats: &Value) -> Result<(), Error> {
        self.host.keep_seats(seats)
    }

    fn seats(&mut self) -> Result<Option<Value>, Error> {
        self.host.seats()
    }

    fn note(&mut self, cause: &str) {
        self.host.note(cause);
    }

    fn open_form(&mut self, entry: &str, values: &Value) -> Result<(), Error> {
        self.host.open_form(entry, values)
    }

    fn cancelled(&mut self) -> bool {
        self.host.cancelled()
    }
}
