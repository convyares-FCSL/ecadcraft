// Adapted from CADCraft, Copyright (c) 2026 ArtCraft Team and the CADCraft contributors, MIT OR Apache-2.0.
//! ARRAY: copies in rows and columns, or round a point. Each copy is a shape of its own.

use serde_json::{Value, json};

use super::params::{bad, bool_or, f64_opt, point_param, point_req, say, str_param, targets};
use super::then::{SelectThen, Then, finished, transform};
use crate::own::doc::{EntityKind, Handle};
use crate::own::geom::{Mat3, TAU, Vec2};
use crate::own::session::{Accept, CommandSpec, Input, Prompt, Result, Session, Step, from_degrees, parse_angle, parse_distance};

const PARAMS: &str = "{handles?, type?: \"rectangular\" (default) | \"polar\"; rows? (1), cols? (1), rowSpacing?, colSpacing?; \
                      center, count, angle? (degrees, default 360), rotate?: bool (default true), base? ([x, y], the point that goes \
                      round when they don't turn; default the last object's own)} → {created}";

pub(super) fn specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec::new("array", "Array", run)
            .menu(&["Modify", "Array"])
            .alias(&["ar"])
            .params(PARAMS)
            .interactive(|_| Ok(Box::new(SelectThen::new(Array::default())))),
    ]
}

/// Most shapes one array makes.
const MOST: u64 = 100_000;

fn check(items: u64, shapes: usize) -> Result<()> {
    let made = items.saturating_mul(shapes.max(1) as u64);
    if made > MOST {
        return Err(say(&format!("The array would create {made} objects; the limit is {MOST}. Use fewer items or select fewer objects.")));
    }
    Ok(())
}

/// Where the copies go; the shapes themselves are in the first row and column.
fn grid(rows: u64, columns: u64, cell: Vec2) -> Vec<Mat3> {
    let places = (0..rows).flat_map(|r| (0..columns).map(move |c| (r, c))).skip(1);
    places.map(|(r, c)| Mat3::translate(Vec2::new(c as f64 * cell.x, r as f64 * cell.y))).collect()
}

/// `items` round `center` over the angle `fill`, turned with it, or upright with `upright` going round.
fn round(center: Vec2, items: u64, fill: f64, upright: Option<Vec2>) -> Vec<Mat3> {
    // All round, the last must not land on the first.
    let gaps = if (fill.abs() - TAU).abs() < 1e-11 { items } else { items.saturating_sub(1) };
    let step = fill / gaps.max(1) as f64;
    let place = |k: u64| {
        let angle = step * k as f64;
        upright.map_or_else(|| Mat3::rotate_about(center, angle), |p| Mat3::translate(p.rotate_about(center, angle) - p))
    };
    (1..items).map(place).collect()
}

/// The point the last of the shapes stands on.
fn own_point(s: &Session, shapes: &[Handle]) -> Option<Vec2> {
    Some(match &s.doc().ok()?.entity(*shapes.last()?)?.kind {
        EntityKind::Arc(a) => a.center.xy(),
        kind => *kind.grips().first()?,
    })
}

fn copy(s: &mut Session, shapes: &[Handle], places: &[Mat3]) -> Result<usize> {
    let mut made = 0;
    for m in places {
        made += transform(s, shapes, m, true)?.len();
    }
    Ok(made)
}

fn run(s: &mut Session, p: &Value) -> Result<Value> {
    let shapes = targets(s, p)?;
    let count = |key: &str| match p.get(key).filter(|v| !v.is_null()) {
        None => Ok(1),
        Some(v) => v.as_u64().filter(|n| *n >= 1).ok_or_else(|| bad("array", format!("`{key}` must be a whole number of at least 1"))),
    };
    let polar = match str_param(p, "type").map(str::to_ascii_lowercase).as_deref() {
        None | Some("rectangular") => false,
        Some("polar") => true,
        Some(_) => return Err(bad("array", "type must be \"rectangular\" or \"polar\"")),
    };
    let places = if polar {
        let center = point_req("array", p, "center")?;
        let items = count("count")?;
        check(items, shapes.len())?;
        let base = point_param(p, "base").or_else(|| own_point(s, &shapes)).unwrap_or(center);
        round(center, items, from_degrees(f64_opt(p, "angle").unwrap_or(360.0)), (!bool_or(p, "rotate", true)).then_some(base))
    } else {
        let (rows, columns) = (count("rows")?, count("cols")?);
        check(rows.saturating_mul(columns), shapes.len())?;
        let spacing = |key| f64_opt(p, key).unwrap_or(0.0);
        grid(rows, columns, Vec2::new(spacing("colSpacing"), spacing("rowSpacing")))
    };
    Ok(json!({ "created": copy(s, &shapes, &places)? }))
}

#[derive(Clone, Copy, Default)]
enum Ask {
    #[default]
    Kind,
    Rows,
    Columns,
    RowDistance,
    /// The other corner of a cell, which gives both distances.
    Cell(Vec2),
    ColumnDistance,
    Center,
    Base,
    Items,
    Fill,
    Turn,
}

#[derive(Default)]
struct Array {
    ask: Ask,
    rows: u64,
    columns: u64,
    row_distance: f64,
    center: Vec2,
    base: Option<Vec2>,
    items: u64,
    fill: f64,
}

impl Array {
    fn finish(&self, s: &mut Session, shapes: &[Handle], places: &[Mat3]) -> Result<Step> {
        copy(s, shapes, places)?;
        finished(s)
    }
    /// What it makes with this answer, for the prompts where the cursor gives one.
    fn cell(&self, cell: Vec2) -> Vec<Mat3> {
        grid(self.rows, self.columns, cell)
    }
}

/// A count typed; `shapes` in each of `others` rows leave room for so many.
fn count(i: &Input, others: u64, shapes: usize) -> Result<u64> {
    let most = (MOST / others.max(1).saturating_mul(shapes.max(1) as u64)).max(1);
    let typed = match i {
        Input::Enter => Some(1),
        Input::Text(t) => t.trim().parse::<u64>().ok(),
        _ => None,
    };
    typed.filter(|n| (1..=most).contains(n)).ok_or_else(|| say(&format!("Requires an integer between 1 and {most}.")))
}

impl Then for Array {
    fn name(&self) -> &'static str {
        "ARRAY"
    }
    fn prompt(&self, s: &Session) -> Prompt {
        let number = |m: &str| Prompt::new(m, Accept::NUMBER);
        let point = |m: &str| Prompt::new(m, Accept::POINT);
        match self.ask {
            Ask::Kind => {
                let last = if s.array_polar { "Polar" } else { "Rectangular" };
                Prompt::new("Enter the type of array", Accept::KEYWORD).kw(&["Rectangular", "Polar"]).default(last)
            }
            Ask::Rows => number("Enter the number of rows (---)").default("1"),
            Ask::Columns => number("Enter the number of columns (|||)").default("1"),
            Ask::RowDistance => Prompt::new("Enter the distance between rows or specify unit cell (---)", Accept::POINT_OR_NUMBER).length(),
            Ask::Cell(a) => point("Specify opposite corner").corner(a),
            Ask::ColumnDistance => number("Specify the distance between columns (|||)").length(),
            Ask::Center => point("Specify center point of array").kw(&["Base"]),
            Ask::Base => point("Specify base point of objects"),
            Ask::Items => number("Enter the number of items in the array"),
            Ask::Fill => number("Specify the angle to fill (+=ccw, -=cw)").default("360"),
            Ask::Turn => Prompt::new("Rotate arrayed objects?", Accept::KEYWORD).kw(&["Yes", "No"]).default("Yes"),
        }
    }
    fn input(&mut self, s: &mut Session, shapes: &[Handle], i: Input) -> Result<Step> {
        let distance = |i: &Input| if let Input::Text(t) = i { parse_distance(t) } else { None }.ok_or_else(|| say("Requires a distance."));
        self.ask = match (self.ask, i) {
            (Ask::Kind, i) => {
                if let Input::Keyword(k) = i {
                    s.array_polar = k == "Polar";
                }
                if s.array_polar { Ask::Center } else { Ask::Rows }
            }
            (Ask::Rows, i) => {
                self.rows = count(&i, 1, shapes.len())?;
                Ask::Columns
            }
            (Ask::Columns, i) => {
                self.columns = count(&i, self.rows, shapes.len())?;
                match (self.rows, self.columns) {
                    (1, 1) => return finished(s),
                    (1, _) => Ask::ColumnDistance,
                    _ => Ask::RowDistance,
                }
            }
            (Ask::RowDistance, Input::Point(a)) => Ask::Cell(a),
            (Ask::RowDistance, i) => {
                self.row_distance = distance(&i)?;
                if self.columns == 1 {
                    return self.finish(s, shapes, &self.cell(Vec2::new(0.0, self.row_distance)));
                }
                Ask::ColumnDistance
            }
            (Ask::Cell(a), Input::Point(b)) => return self.finish(s, shapes, &self.cell(b - a)),
            (Ask::ColumnDistance, i) => return self.finish(s, shapes, &self.cell(Vec2::new(distance(&i)?, self.row_distance))),
            (Ask::Center, Input::Keyword(_)) => Ask::Base,
            (Ask::Center, Input::Point(p)) => {
                self.center = p;
                Ask::Items
            }
            (Ask::Base, Input::Point(p)) => {
                self.base = Some(p);
                Ask::Center
            }
            (Ask::Items, i @ Input::Text(_)) => {
                self.items = count(&i, 1, shapes.len())?;
                Ask::Fill
            }
            (Ask::Fill, i) => {
                self.fill = if let Input::Text(t) = i { parse_angle(&t).ok_or_else(|| say("Requires a valid angle in degrees."))? } else { TAU };
                Ask::Turn
            }
            (Ask::Turn, i) => {
                let upright = matches!(i, Input::Keyword(k) if k == "No");
                let base = upright.then(|| self.base.or_else(|| own_point(s, shapes)).unwrap_or(self.center));
                return self.finish(s, shapes, &round(self.center, self.items, self.fill, base));
            }
            (ask, _) => ask,
        };
        Ok(Step::Continue)
    }
}
