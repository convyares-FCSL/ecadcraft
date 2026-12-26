//! The plain outline: a component of the design, `ECAD outline`, that holds one box per part, for SolidCraft's own views
//! to draw. A maker's screws, slots and lettering never reach that drawing, it stays small whatever the models weigh,
//! and a person moves, scales, dimensions and details its views as any others.
//!
//! # Semantics
//! - A box is as wide and high as its part seen from the front: the plate or door, each rail and trunking body that
//!   does not lie within another ([`pieces`]), each device round everything it holds, the same as its outline in the
//!   drawing map. How deep it stands is only its order: the face at the back, then the rails and trunking, then the
//!   devices, the smallest in front, so no line of a rail crosses a device.
//! - **It is no part of the panel.** The component is suppressed in the design and in every row of its configuration
//!   table but one of its own, which the outline's views draw. So nothing of it is in a measurement, a bill of materials,
//!   an interference check, an export or another view, and `design` never reads it as a part, not even while a person
//!   has that row active.
//! - It is known by the ids kept in the design, never by name. Whatever a person deleted of it is made again.
//! - Each part keeps its box, by the feature that made it, from one drawing to the next: the box is moved and resized,
//!   so a dimension on it still finds it.
//! - SolidCraft adds a view of the component only while it is not suppressed. For that it is switched on ([`Outline::show`])
//!   and off again ([`Outline::hide`]) by activating the design's own row, which would undo changes the row does not hold:
//!   a design with such changes is refused instead.
//!
//! Excludes: the views and the sheet (`page`), and which part is on which face (`standing`).

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Value, json};

use crate::design::{Built, Design};
use crate::drawing_map::LooksAt;
use crate::layout::Block;
use crate::{Error, Host};

/// The role the component carries, so it is never read as a part.
pub(crate) const ROLE: &str = "outline";
/// The component's name and that of its configuration row.
const NAME: &str = "ECAD outline";
/// Lengths nearer than this are the same, in millimetres.
const SAME_MM: f64 = 0.02;
/// Smallest side of a box, and how deep each is and stands clear of the next.
const MIN_SIDE_MM: f64 = 0.1;
const DEEP_MM: f64 = 1.0;

/// A rectangle seen from the front: its lowest and highest x and z.
type Rect = [[f64; 2]; 2];

/// One box of the outline: the part it stands for, its name and its rectangle.
#[derive(Debug, Clone)]
pub(crate) struct Piece {
    key: String,
    name: String,
    rect: Rect,
}

fn rect(b: &Block) -> Rect {
    [[b.min[0], b.min[2]], [b.max[0], b.max[2]]]
}

/// The boxes of one face, from the back: `face` (or all of the face's component when it cannot be measured from), its
/// rails and trunking, and its devices.
pub(crate) fn pieces(members: &[(usize, &Built)], face: Option<&Block>) -> Vec<Piece> {
    let of = |roles: &'static [&'static str]| members.iter().map(|(_, c)| *c).filter(move |c| roles.contains(&c.role.as_str()));
    let parts: Vec<Block> = of(&["plate", "door"]).filter_map(Built::block).collect();
    let mut out: Vec<Piece> = (face.cloned().or_else(|| Block::around("face", parts.iter())).iter())
        .map(|b| Piece { key: "face".into(), name: "Outline of the face".into(), rect: rect(b) })
        .collect();
    let runs: Vec<Piece> = of(&["plate runs", "door runs", "plate run", "door run"])
        .flat_map(|c| &c.bodies)
        // By the body's own placement: one rail model placed twice has two bodies of one name.
        .map(|b| Piece { key: format!("run {}/{}", json!(b.path), b.name()), name: format!("Outline of {}", b.name()), rect: rect(&b.block) })
        .collect();
    let within = |a: &Rect, b: &Rect| (0..2).all(|k| a[0][k] >= b[0][k] - SAME_MM && a[1][k] <= b[1][k] + SAME_MM);
    let left_out =
        |i: usize, a: &Piece| runs.iter().enumerate().any(|(j, b)| i != j && within(&a.rect, &b.rect) && (j < i || !within(&b.rect, &a.rect)));
    out.extend(runs.iter().enumerate().filter(|(i, a)| !left_out(*i, a)).map(|(_, a)| a.clone()));
    let mut devices: Vec<Piece> = of(&["device"])
        .filter_map(|c| {
            Some(Piece { key: format!("device {}", c.device.as_deref()?), name: format!("Outline of {}", c.name), rect: rect(&c.block()?) })
        })
        .collect();
    let area = |p: &Piece| (p.rect[1][0] - p.rect[0][0]) * (p.rect[1][1] - p.rect[0][1]);
    devices.sort_by(|a, b| area(b).total_cmp(&area(a)));
    out.extend(devices);
    out
}

/// One box as it is kept: the feature that made it and its corner and sides.
#[derive(Debug, Clone)]
struct Box {
    feature: i64,
    sides: Value,
}

/// The boxes of one face as they are kept: their component, its placement and each box's feature.
#[derive(Debug, Clone, Default)]
struct Side {
    component: i64,
    occurrence: i64,
    boxes: BTreeMap<String, Box>,
}

/// The outline's component in the design.
#[derive(Debug, Clone, Default)]
pub(crate) struct Outline {
    component: i64,
    occurrence: i64,
    /// Its own configuration row.
    row: i64,
    sides: BTreeMap<&'static str, Side>,
    /// Whether it is not suppressed now.
    live: bool,
    /// The row of the design that was active, and whether the design has changes that row does not hold.
    active: Option<i64>,
    unsaved: bool,
    /// Whether it was in the design before and some of it had to be made again.
    pub(crate) remade: bool,
}

/// The id of the component kept as `saved`.
pub(crate) fn component_of(saved: &Value) -> Option<i64> {
    saved["component"].as_i64()
}

fn id_of(reply: &Value, key: &str, command: &str) -> Result<i64, Error> {
    reply[key].as_i64().ok_or_else(|| Error::command(command, format!("its reply names no {key}")))
}

impl Outline {
    fn from_saved(saved: &Value) -> Option<Outline> {
        let id = |v: &Value| v.as_i64();
        let mut sides = BTreeMap::new();
        for looks in [LooksAt::Plate, LooksAt::Door] {
            let s = &saved["sides"][looks.word()];
            if let (Some(component), Some(occurrence)) = (id(&s["component"]), id(&s["occurrence"])) {
                let boxes = s["boxes"]
                    .as_object()
                    .into_iter()
                    .flatten()
                    .filter_map(|(k, b)| Some((k.clone(), Box { feature: b["feature"].as_i64()?, sides: b["sides"].clone() })))
                    .collect();
                sides.insert(looks.word(), Side { component, occurrence, boxes });
            }
        }
        Some(Outline {
            component: component_of(saved)?,
            occurrence: id(&saved["occurrence"])?,
            row: id(&saved["row"]).unwrap_or_default(),
            sides,
            ..Outline::default()
        })
    }

    pub(crate) fn to_json(&self) -> Value {
        let sides: serde_json::Map<String, Value> = (self.sides.iter())
            .map(|(k, s)| {
                let boxes: serde_json::Map<String, Value> =
                    s.boxes.iter().map(|(k, b)| (k.clone(), json!({"feature": b.feature, "sides": b.sides}))).collect();
                ((*k).to_string(), json!({"component": s.component, "occurrence": s.occurrence, "boxes": boxes}))
            })
            .collect();
        json!({"component": self.component, "occurrence": self.occurrence, "row": self.row, "sides": sides})
    }

    /// The component with the boxes of `wanted` in it, made or brought up to date.
    ///
    /// # Errors
    /// `unsupported` when it would have to be switched on, or off after the person switched it on, in a design with changes
    /// its active row does not hold; whatever a command refuses.
    pub(crate) fn update(
        host: &mut dyn Host, saved: &Value, table: Value, design: &Design, wanted: &[(LooksAt, Vec<Piece>)],
    ) -> Result<Outline, Error> {
        let kept = Outline::from_saved(saved);
        // Its row outlives the component. It is used again, as the views name it, and SolidCraft judges what a view is
        // pointed at by the row the view names before that.
        let row = kept.as_ref().map(|o| o.row);
        let mut o = match kept.filter(|o| design.components.contains_key(&o.component)) {
            Some(o) => Outline { live: design.outline_live, ..o },
            None => Outline { remade: row.is_some(), row: row.unwrap_or_default(), ..Outline::default() },
        };
        o.active = active_row(&table);
        o.unsaved = !rows(&table).is_empty() && table["matches"] != true;
        if o.live && o.active != Some(o.row) {
            // Switched on by the person: [`Outline::hide`] activates their row.
            o.may_switch()?;
        }
        if o.component == 0 {
            // Made switched on, so it has to be switched off after.
            o.may_switch()?;
            let made = host.run("component.create", &json!({"name": NAME, "parent": 0, "activate": false}))?;
            o.component = id_of(&made, "component", "component.create")?;
            o.occurrence = id_of(&made, "occurrence", "component.create")?;
            o.live = true;
            host.run(
                "component.metadata.set",
                &json!({"component": o.component, "properties": {"ecad.role": ROLE},
                        "description": "Plain shapes ECAD Panel draws the outline from. Not a part of the panel. It may be deleted: the next outline drawing makes it again."}),
            )?;
        }
        for (looks, pieces) in wanted {
            o.update_side(host, *looks, pieces, design)?;
        }
        host.run("component.activate", &json!({"component": design.active}))?;
        o.keep_out_of_every_other_row(host, table)?;
        Ok(o)
    }

    fn update_side(&mut self, host: &mut dyn Host, looks: LooksAt, pieces: &[Piece], design: &Design) -> Result<(), Error> {
        let mut side = match self.sides.remove(looks.word()).filter(|s| design.components.contains_key(&s.component)) {
            Some(s) => s,
            None => {
                self.show(host)?;
                let name = format!("{NAME}: {}", looks.word());
                let made = host.run("component.create", &json!({"name": name, "parent": self.component, "activate": false}))?;
                host.run("component.metadata.set", &json!({"component": made["component"], "properties": {"ecad.role": ROLE}}))?;
                Side {
                    component: id_of(&made, "component", "component.create")?,
                    occurrence: id_of(&made, "occurrence", "component.create")?,
                    boxes: BTreeMap::new(),
                }
            }
        };
        let mut before = std::mem::take(&mut side.boxes);
        let all_there = design.components.get(&side.component) == Some(&before.len());
        let mut active = false;
        for (i, p) in pieces.iter().enumerate() {
            let front = -(2.0 * i as f64 + 1.0) * DEEP_MM;
            let [lo, hi] = p.rect;
            let mut args = json!({"corner": [lo[0], front, lo[1]], "length": (hi[0] - lo[0]).max(MIN_SIDE_MM), "width": DEEP_MM,
                                  "height": (hi[1] - lo[1]).max(MIN_SIDE_MM)});
            let sides = args.clone();
            if let Some(kept) = before.remove(&p.key) {
                let feature = kept.feature;
                if all_there && kept.sides == sides {
                    side.boxes.insert(p.key.clone(), kept);
                    continue;
                }
                match host.run("timeline.edit", &json!({"feature": feature, "set": args})) {
                    Ok(_) => {
                        side.boxes.insert(p.key.clone(), Box { feature, sides });
                        continue;
                    }
                    // The person deleted the box: it is made again below.
                    Err(Error::Command { .. }) => self.remade = true,
                    Err(e) => return Err(e),
                }
            }
            if !active {
                host.run("component.activate", &json!({"component": side.component}))?;
                active = true;
            }
            args["name"] = json!(p.name);
            args["body_name"] = json!(p.name);
            let made = host.run("solid.box", &args)?;
            side.boxes.insert(p.key.clone(), Box { feature: id_of(&made, "feature", "solid.box")?, sides });
        }
        // Parts that are gone or on another face. One the person deleted already is no loss.
        for gone in before.into_values() {
            match host.run("timeline.delete", &json!({"feature": gone.feature})) {
                Ok(_) | Err(Error::Command { .. }) => {}
                Err(e) => return Err(e),
            }
        }
        self.sides.insert(looks.word(), side);
        Ok(())
    }

    fn column(&self) -> String {
        format!("suppress_occurrence:{}", self.occurrence)
    }

    fn set_row(&self, host: &mut dyn Host, row: i64, suppressed: bool) -> Result<(), Error> {
        let mut values = serde_json::Map::new();
        values.insert(self.column(), json!(suppressed.to_string()));
        host.run("config.row", &json!({"name": row, "values": values, "reply": "short"})).map(|_| ())
    }

    /// Give the component its column in the design's table and its own row, the only one it is not suppressed in.
    fn keep_out_of_every_other_row(&mut self, host: &mut dyn Host, mut table: Value) -> Result<(), Error> {
        let column = self.column();
        if !table["columns"].as_array().is_some_and(|c| c.iter().any(|v| *v == json!(column))) {
            table = host.run("config.configure", &json!({"occurrences": [self.occurrence]}))?;
            self.active = active_row(&table);
        }
        let rows = rows(&table);
        if !rows.iter().any(|(id, _, _)| *id == self.row) {
            let taken: BTreeSet<&str> = rows.iter().map(|(_, name, _)| *name).collect();
            let name = std::iter::once(NAME.to_string()).chain((2..).map(|n| format!("{NAME} {n}"))).find(|n| !taken.contains(n.as_str()));
            let made = host.run("config.row", &json!({"name": name, "reply": "short"}))?;
            self.row = id_of(&made, "id", "config.row")?;
            self.set_row(host, self.row, false)?;
        }
        for (id, _, values) in rows {
            let suppressed = id != self.row;
            if values[&column] != json!(suppressed.to_string()) {
                self.set_row(host, id, suppressed)?;
            }
        }
        Ok(())
    }

    /// Whether the design's row may be activated: not when that would undo changes the row does not hold.
    fn may_switch(&self) -> Result<(), Error> {
        if !self.unsaved {
            return Ok(());
        }
        Err(Error::Unsupported(
            "this design has changes its active configuration does not hold, and drawing the outline would undo them: save them to the configuration first (Configurations, Update from design), or draw in full detail, which leaves the configurations alone".into(),
        ))
    }

    /// Switch the component on, so a view of it can be added or pointed at it.
    ///
    /// # Errors
    /// `unsupported` for a design with changes its active row does not hold; whatever a command refuses.
    pub(crate) fn show(&mut self, host: &mut dyn Host) -> Result<(), Error> {
        if self.live {
            return Ok(());
        }
        self.may_switch()?;
        let active = self.active.ok_or_else(|| Error::command("config.table", "it names no active row"))?;
        self.set_row(host, active, false)?;
        host.run("config.activate", &json!({"row": active, "reply": "short"}))?;
        self.set_row(host, active, true)?;
        self.live = true;
        Ok(())
    }

    /// Switch it off again; not while the person has its own row active, who sees it because of that.
    ///
    /// # Errors
    /// Whatever a command refuses.
    pub(crate) fn hide(&mut self, host: &mut dyn Host) -> Result<(), Error> {
        if !self.live || self.active == Some(self.row) {
            return Ok(());
        }
        host.run("config.activate", &json!({"row": self.active, "reply": "short"}))?;
        self.live = false;
        Ok(())
    }

    /// What a view of one face draws, as `drawing.view.base` and `drawing.view.edit` take it.
    pub(crate) fn view_of(&self, looks: LooksAt) -> Value {
        let inner = self.sides.get(looks.word()).map(|s| s.occurrence);
        json!({"source": {"occurrences": [[self.occurrence, inner]]}, "configuration": self.row, "shows": "all"})
    }
}

/// Whether the outline's own row, kept in `saved`, is the active one of `table` while another row holds the panel otherwise,
/// so what is drawn now may not be the panel as the person has it. A row holds what the table has a column for, as it
/// was when the row was made.
pub(crate) fn drawn_in_own_row(saved: &Value, table: &Value) -> bool {
    let own = saved["row"].as_i64();
    if own.is_none() || active_row(table) != own {
        return false;
    }
    let ours = format!("suppress_occurrence:{}", saved["occurrence"]);
    let holds =
        |v: &Value| v.as_object().into_iter().flatten().filter(|(k, _)| **k != ours).map(|(k, v)| (k.clone(), v.clone())).collect::<BTreeMap<_, _>>();
    let rows = rows(table);
    let in_own = rows.iter().find(|(id, _, _)| Some(*id) == own).map(|(_, _, v)| holds(v));
    table["matches"] != true || rows.iter().any(|(_, _, v)| Some(holds(v)) != in_own)
}

/// A configuration table's rows: each one's id, name and values.
fn rows(table: &Value) -> Vec<(i64, &str, &Value)> {
    let list = table["rows"].as_array().into_iter().flatten();
    list.filter_map(|r| Some((r["id"].as_i64()?, r["name"].as_str()?, &r["values"]))).collect()
}

fn active_row(table: &Value) -> Option<i64> {
    let name = table["active"].as_str()?;
    rows(table).into_iter().find(|(_, n, _)| *n == name).map(|(id, _, _)| id)
}
