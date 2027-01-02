//! One symbol's file read into a definition.
//!
//! # Semantics
//! - A word that is not known is an error, at any depth, with its place in the file.
//! - `dashed` is a link drawn as short lines from its first point to its second: each `dash` long with `gap` between, 0.75 and 0.5 mm
//!   when nothing is said.
//! - `arc` is a middle, a radius and two angles in radians, anticlockwise from the first. `bulges` bends the sides of a `path` or a `shape`, each by
//!   its number from 0.
//! - `repeat`, `contacts` and `more` make a symbol that draws itself: its `drawing` and `terminals` are then what is drawn once, and the whole is worked
//!   out of them when it is read.
//! - `panel` is how the device stands on a panel, and its `seats` name terminals of the symbol. `drawn_for` is the drawing the symbol is made for.
//! - A terminal's printed name is its key unless `label` says another; an empty one prints none.

use ecad_model::geometry::units::Radians;
use ecad_model::objects::behaviour::{Behaviour, Function, FunctionKey};
use ecad_model::objects::smart::{Contacts, Once, Repeat, Role, Smart, WorkedBy};
use ecad_model::{
    Accepts, Bulges, ConnectionPointDef, Definition, DefinitionName, DeviceType, DrawnFor, PanelSide, PartRole, PointKey, PointLabel, PointRole,
    Polarity, Primitive, Pt, SlotText, SymbolDefaults, TextHAlign, TextSlot, TextVAlign,
};
use serde::Deserialize;
use serde::de::IgnoredAny;
use std::collections::BTreeMap;
use std::ops::Range;
use toml::Spanned;

use crate::findings::{Place, line};

/// A symbol's file that does not read.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{file}{}: {why}", .line.map(|n| format!(", line {n}")).unwrap_or_default())]
pub(crate) struct ReadError {
    file: String,
    /// The line of the fault, where it has one.
    pub(crate) line: Option<u32>,
    pub(crate) why: String,
}

/// The most short lines one `dashed` gives.
const MOST_DASHES: usize = 64;
const DASH: f64 = 0.75;
const GAP: f64 = 0.5;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    name: DefinitionName,
    #[serde(default)]
    part: PartRole,
    #[serde(default)]
    device: DeviceType,
    #[serde(default)]
    bridges: Vec<Vec<PointKey>>,
    #[serde(default)]
    defaults: SymbolDefaults,
    #[serde(default)]
    terminals: Vec<Terminal>,
    drawing: Vec<Spanned<Drawn>>,
    repeat: Option<Repeat>,
    contacts: Option<Ready>,
    #[serde(default)]
    panel: PanelSide,
    #[serde(default)]
    drawn_for: DrawnFor,
    #[serde(default)]
    texts: Vec<Text>,
    #[serde(default)]
    works: Function,
    #[serde(default)]
    also_works: BTreeMap<FunctionKey, Function>,
    // What the reader of its first lines says already.
    #[serde(rename = "format")]
    _format: IgnoredAny,
    #[serde(rename = "key")]
    _key: IgnoredAny,
    #[serde(rename = "number")]
    _number: IgnoredAny,
    #[serde(rename = "version")]
    _version: IgnoredAny,
    #[serde(rename = "search")]
    _search: Option<IgnoredAny>,
    #[serde(rename = "group")]
    _group: IgnoredAny,
    #[serde(rename = "letter")]
    _letter: Option<IgnoredAny>,
    #[serde(rename = "joins")]
    _joins: IgnoredAny,
    #[serde(rename = "poles")]
    _poles: Option<IgnoredAny>,
    #[serde(rename = "may_stay_unwired")]
    _may_stay_unwired: Option<IgnoredAny>,
    #[serde(rename = "needs_wire")]
    _needs_wire: Option<IgnoredAny>,
    #[serde(rename = "names")]
    _names: Option<IgnoredAny>,
    #[serde(rename = "replaces")]
    _replaces: Option<IgnoredAny>,
    #[serde(rename = "was")]
    _was: Option<IgnoredAny>,
    #[serde(rename = "size_of")]
    _size_of: Option<IgnoredAny>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Terminal {
    key: PointKey,
    label: Option<String>,
    at: [f64; 2],
    #[serde(default)]
    accepts: Accepts,
    polarity: Option<Polarity>,
    role: Option<PointRole>,
    earth: Option<bool>,
    more: Option<Role>,
}

/// The ready contacts of a symbol. Which there are is said by `works`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Ready {
    at: [f64; 2],
    spacing: f64,
    #[serde(default)]
    worked_by: WorkedBy,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Text {
    text: SlotText,
    at: [f64; 2],
    #[serde(default)]
    h: TextHAlign,
    #[serde(default)]
    v: TextVAlign,
    #[serde(default)]
    rotation: Radians,
}

/// One thing drawn: exactly one of its first eight, the others say how.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Drawn {
    line: Option<[f64; 4]>,
    dashed: Option<[f64; 4]>,
    circle: Option<[f64; 3]>,
    path: Option<Vec<[f64; 2]>>,
    shape: Option<Vec<[f64; 2]>>,
    text: Option<String>,
    arc: Option<[f64; 5]>,
    point: Option<[f64; 2]>,
    #[serde(default)]
    bulges: Bulges,
    dash: Option<f64>,
    gap: Option<f64>,
    at: Option<[f64; 2]>,
    height: Option<f64>,
    #[serde(default)]
    rotation: Radians,
    #[serde(default)]
    halign: TextHAlign,
    #[serde(default)]
    valign: TextVAlign,
    width: Option<f64>,
    more: Option<Role>,
}

const fn pt([x, y]: [f64; 2]) -> Pt {
    Pt { x, y }
}

/// The short lines of a link from `a` to `b`, which is level or upright.
fn dashes([ax, ay, bx, by]: [f64; 4], dash: f64, gap: f64) -> Vec<Primitive> {
    let level = ay == by;
    let (from, to) = if level { (ax, bx) } else { (ay, by) };
    let at = |v: f64| if level { Pt { x: v, y: ay } } else { Pt { x: ax, y: v } };
    let mut out = Vec::new();
    let mut v = from;
    while v < to && out.len() < MOST_DASHES {
        out.push(Primitive::Line { a: at(v), b: at((v + dash).min(to)) });
        v += dash + gap;
    }
    out
}

impl Drawn {
    fn into_graphics(self) -> Result<Vec<Primitive>, &'static str> {
        let given = [self.line.is_some(), self.dashed.is_some(), self.circle.is_some(), self.arc.is_some(), self.point.is_some()];
        let listed = [self.path.is_some(), self.shape.is_some(), self.text.is_some()];
        if given.into_iter().chain(listed).filter(|is| *is).count() != 1 {
            return Err("each entry of `drawing` is one line, dashed, circle, arc, point, path, shape or text");
        }
        if !self.bulges.is_straight() && self.path.is_none() && self.shape.is_none() {
            return Err("only the sides of a path or a shape have `bulges`");
        }
        let corners = self.path.as_ref().or(self.shape.as_ref()).map_or(0, Vec::len);
        if !self.bulges.fit(corners, self.shape.is_some()) {
            return Err("`bulges` names a side that is not there");
        }
        let bulges = self.bulges;
        let many = |points: Vec<[f64; 2]>, closed| Primitive::Polyline { vertices: points.into_iter().map(pt).collect(), closed, bulges };
        let one = match (self.line, self.dashed, self.circle, self.path, self.shape, self.text) {
            (Some([ax, ay, bx, by]), None, None, None, None, None) => Primitive::Line { a: pt([ax, ay]), b: pt([bx, by]) },
            (None, Some(link), None, None, None, None) => {
                let (dash, gap) = (self.dash.unwrap_or(DASH), self.gap.unwrap_or(GAP));
                let straight = link[1] == link[3] || link[0] == link[2];
                if !straight || !(dash > 0.0 && gap >= 0.0) {
                    return Err("a dashed link is level or upright, with a dash longer than 0");
                }
                return Ok(dashes(link, dash, gap));
            }
            (None, None, Some([x, y, radius]), None, None, None) => Primitive::Circle { center: pt([x, y]), radius },
            (None, None, None, Some(points), None, None) => many(points, false),
            (None, None, None, None, Some(points), None) => many(points, true),
            (None, None, None, None, None, Some(value)) => Primitive::Text {
                at: pt(self.at.ok_or("a text needs `at`")?),
                height: self.height.ok_or("a text needs `height`")?,
                rotation: self.rotation,
                value,
                halign: self.halign,
                valign: self.valign,
                width: self.width,
            },
            _ => match (self.arc, self.point) {
                (Some([x, y, radius, start, end]), _) => Primitive::Arc { center: pt([x, y]), radius, start, end },
                (None, Some(at)) => Primitive::Point { at: pt(at) },
                (None, None) => return Err("each entry of `drawing` draws something"),
            },
        };
        Ok(vec![one])
    }
}

/// The definition `text`, the file `file`, holds.
pub(crate) fn definition(file: &str, text: &str) -> Result<Definition, ReadError> {
    let fail = |at: Option<Range<usize>>, why: String| {
        let line = match at.map(|at| line(text, &at)) {
            Some(Place::Line(n)) => Some(n),
            _ => None,
        };
        ReadError { file: file.to_string(), line, why }
    };
    let read: File = toml::from_str(text).map_err(|e| fail(e.span(), e.message().to_string()))?;
    let mut graphics = Vec::new();
    for d in read.drawing {
        let at = d.span();
        let d = d.into_inner();
        let more = d.more;
        let drawn = d.into_graphics().map_err(|e| fail(Some(at), e.to_string()))?;
        graphics.extend(drawn.into_iter().map(|g| Once { piece: g.into(), more }));
    }
    let mut connection_points = Vec::new();
    for t in read.terminals {
        let printed = t.label.unwrap_or_else(|| t.key.to_string());
        let label = (!printed.is_empty()).then(|| PointLabel::new(&printed)).transpose().map_err(|e| fail(None, format!("{}: {e}", t.key)))?;
        let piece = ConnectionPointDef { key: t.key, label, at: pt(t.at), accepts: t.accepts, polarity: t.polarity, role: t.role, earth: t.earth };
        connection_points.push(Once { piece, more: t.more });
    }
    let contacts = read.contacts.map(|c| Contacts { at: pt(c.at), spacing: c.spacing, worked_by: c.worked_by });
    let smart = Smart { graphics, points: connection_points, repeat: read.repeat, contacts };
    // One that says nothing of it is as it is drawn.
    let says_more = smart.graphics.iter().any(|g| g.more.is_some()) || smart.points.iter().any(|p| p.more.is_some());
    let draws_itself = smart.repeat.is_some() || smart.contacts.is_some() || says_more;
    if let Some(why) = smart.problem().filter(|_| draws_itself) {
        return Err(fail(None, why));
    }
    let (graphics, connection_points, smart) = if draws_itself {
        (Vec::new(), Vec::new(), Some(Box::new(smart)))
    } else {
        let Smart { graphics, points, .. } = smart;
        (graphics.into_iter().map(|g| g.piece).collect(), points.into_iter().map(|p| p.piece).collect(), None)
    };
    let mut made = Definition {
        graphics,
        connection_points,
        smart,
        bridges: read.bridges,
        texts: read.texts.into_iter().map(|t| TextSlot { text: t.text, at: pt(t.at), h: t.h, v: t.v, rotation: t.rotation }).collect(),
        defaults: read.defaults,
        device_type: read.device,
        part_role: read.part,
        behaviour: Box::new(Behaviour { main: read.works, further: read.also_works }),
        panel: Box::new(read.panel),
        drawn_for: read.drawn_for,
        ..Definition::new(read.name)
    };
    made.draw_itself();
    let keys: Vec<PointKey> = made.connection_points.iter().map(|p| p.key.clone()).collect();
    if let Some(why) = made.panel.problem(&keys) {
        return Err(fail(None, format!("`panel`: {why}")));
    }
    Ok(made)
}
