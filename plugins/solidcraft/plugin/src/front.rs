//! The cabinet's own directions: the Front and Top of the design, as SolidCraft's **Set as Front** and **Set as Top** have them.
//!
//! # Semantics
//! - The plugin works in the cabinet's directions: x to the right, the front towards negative y, z up. A [`Frame`] turns them into the design's
//!   and back. It is made of axes, so a box stays a box and no number loses a digit.
//! - A design nobody gave a Front and Top has SolidCraft's own: the front towards negative y with z up, or towards z with y up for a person whose
//!   up axis is Y. SolidCraft tells that preference only with a view it turned to, so it counts from the first click on a row that turned it.
//! - Nothing else says where the front is: not the door, which may stand open, nor the plate. One case is noticed, a plate that does not lie flat across
//!   the front ([`misfit`]).
//! - SolidCraft has no command that tells Front and Top alone. [`read`] saves a view, which SolidCraft notes them with, lists it, and goes back to a
//!   checkpoint: the person's view, the design and its undo steps stay as they are. That drops the selection, which is put back.
//! - What was read is kept in the plugin's settings of this user for the design that is open, for the runs that do not read it (`seam`).
//!
//! Excludes: which numbers of which commands are turned (`seam`).

use serde_json::{Value, json};

use crate::design::Built;
use crate::facing::{self, NOT_TURNED, Rotation, Side};
use crate::role::Role;
use crate::sheet::{Sheet, Sheets};
use crate::{Error, Host};

/// The view that is saved to read them, and gone again.
const VIEW: &str = "ECAD panel";
/// The faces seen in SolidCraft's six named views, as they look at the design itself.
const VIEWS: [Side; 6] = [Side::DoorOutside, Side::BackOutside, Side::LeftOutside, Side::RightOutside, Side::TopOutside, Side::BottomOutside];

/// The way out of the front and up of a cabinet, and what follows from them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Frame {
    /// The turn from the design's directions to the cabinet's.
    turn: Rotation,
}

impl Default for Frame {
    fn default() -> Frame {
        Frame { turn: NOT_TURNED }
    }
}

impl Frame {
    /// That of a design whose `front` and `top` look these ways, or `None` when they are not two axes at right angles.
    fn of(front: [f64; 3], top: [f64; 3]) -> Option<Frame> {
        let is_axis = |v: [f64; 3]| v.iter().filter(|c| c.abs() == 1.0).count() == 1 && v.iter().filter(|c| **c == 0.0).count() == 2;
        let is_square = (0..3).all(|k| front[k] == 0.0 || top[k] == 0.0);
        if !(is_axis(front) && is_axis(top) && is_square) {
            return None;
        }
        let right = [1, 2, 0].map(|k| top[k] * front[(k + 1) % 3] - top[(k + 1) % 3] * front[k]);
        let back = front.map(|v| 0.0 - v);
        Some(Frame { turn: [0, 1, 2].map(|k| [right[k] + 0.0, back[k], top[k]]) })
    }

    /// The place or direction `p` of the design, as the cabinet has it.
    pub fn to_cabinet(&self, p: [f64; 3]) -> [f64; 3] {
        facing::turned(&self.turn, p)
    }

    /// The place or direction `p` of the cabinet, as the design has it.
    pub fn to_design(&self, p: [f64; 3]) -> [f64; 3] {
        facing::turned(&facing::back(&self.turn), p)
    }

    /// The box from `min` to `max` of the design as the cabinet has it, or with `is_back` the other way round.
    pub(crate) fn corners(&self, min: [f64; 3], max: [f64; 3], is_back: bool) -> ([f64; 3], [f64; 3]) {
        let [p, q] = [min, max].map(|p| if is_back { self.to_design(p) } else { self.to_cabinet(p) });
        ([0, 1, 2].map(|k| p[k].min(q[k])), [0, 1, 2].map(|k| p[k].max(q[k])))
    }

    /// How a part stands to the cabinet that is turned by `r` in the design.
    pub(crate) fn turned(&self, r: &Rotation) -> Rotation {
        facing::after(&self.turn, r)
    }

    /// SolidCraft's name for the view of the design that looks at `side` of the cabinet, and whether that is seen upright in it or upside down, and not
    /// on its side.
    pub(crate) fn view(&self, side: Side) -> (&'static str, bool) {
        let [_, up, out] = side.axes().map(|a| self.to_design(a));
        let seen = VIEWS.into_iter().find(|s| s.axes()[2] == out).unwrap_or(side);
        let is_level = (0..3).all(|k| up[k].abs() == seen.axes()[1][k].abs());
        (seen.view(), is_level)
    }
}

/// What is known of the design's Front and Top.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Known {
    /// `{front, top}` as SolidCraft has them, or null for a design with none of its own; `None` while nobody read them since the design was opened.
    pub(crate) own: Option<Value>,
    /// Whether the person's up axis is Y.
    pub(crate) is_y_up: bool,
}

impl Known {
    pub(crate) fn frame(&self) -> Frame {
        let way = |v: &Value| Some([v[0].as_f64()?, v[1].as_f64()?, v[2].as_f64()?]);
        let own = self.own.as_ref().and_then(|own| Frame::of(way(&own["front"])?, way(&own["top"])?));
        let default = if self.is_y_up { Frame::of([0.0, 0.0, 1.0], [0.0, 1.0, 0.0]) } else { None };
        own.or(default).unwrap_or_default()
    }

    /// What was kept last.
    pub(crate) fn kept(host: &mut dyn Host) -> Result<Known, Error> {
        let kept = host.known_view()?.unwrap_or_default();
        Ok(Known { own: kept.get("own").cloned(), is_y_up: kept["up"] == "y" })
    }

    pub(crate) fn keep(&self, host: &mut dyn Host) -> Result<(), Error> {
        let mut kept = json!({"up": if self.is_y_up { "y" } else { "z" }});
        if let Some(own) = &self.own {
            kept["own"] = own.clone();
        }
        host.keep_known_view(&kept)
    }
}

/// The `item` of a selection as it is selected again: `kind` is its `type` once more.
fn as_set(item: &Value) -> Value {
    let mut item = item.clone();
    if let Some(of) = item.as_object_mut() {
        of.remove("kind");
    }
    item
}

/// The design's own Front and Top as they are now, null for a design with none.
///
/// # Errors
/// `unsupported` for a SolidCraft that does not list the view; whatever a command refuses.
pub(crate) fn read(host: &mut dyn Host) -> Result<Value, Error> {
    let selected = host.run("selection.get", &json!({"detail": false}))?;
    let before = host.run("edit.checkpoint", &json!({"internal": true}))?["checkpoint"].take();
    // With no `frame` in it, SolidCraft takes the camera as one in the design's own and saves that with it.
    let saved = host.run("view.save", &json!({"name": VIEW, "camera": {"target": [0.0, 0.0, 0.0], "yaw": 0.0, "pitch": 0.0, "distance": 100.0}}));
    let reply = saved.and_then(|_| host.run("view.list", &json!({})));
    // Before an error is told, so that the view never stays.
    host.run("edit.restore_checkpoint", &json!({"checkpoint": before, "keep": false}))?;
    let reply = reply?;
    let items: Vec<Value> = selected["items"].as_array().into_iter().flatten().map(as_set).collect();
    if !items.is_empty() {
        match host.run("select.set", &json!({"items": items})) {
            // What cannot be selected again is no reason to stop.
            Err(Error::Command { .. }) => {}
            done => drop(done?),
        }
    }
    let saved = crate::listed(&reply, "view.list", "views")?.iter().find(|v| v["name"] == VIEW);
    Ok(saved.ok_or_else(|| crate::unfit("SolidCraft's command `view.list` does not list a view that was saved"))?["frame"].clone())
}

/// That the mounting plate among `built` does not lie flat across the front, and what to do, as a sentence without its end; `None` when it does, or has
/// no body.
pub(crate) fn misfit(built: &[Built]) -> Option<String> {
    let is_there = built.iter().any(|c| c.role == Role::Plate && !c.bodies.is_empty());
    (is_there && matches!(Sheets::of(built).plate, Sheet::Unknown(_))).then(|| {
        "the part assigned as Mounting plate does not lie flat across the design's Front, from where every place is measured. In SolidCraft look straight at the cabinet's door and choose Set as Front, then straight at its top and choose Set as Top. If the view Front shows the door already, another part is the mounting plate: assign that"
            .into()
    })
}
