// Adapted from CADCraft, Copyright (c) 2026 ArtCraft Team and the CADCraft contributors, MIT OR Apache-2.0.
//! ZOOM and PAN: the part of the page the window shows. Neither is an undo step; Previous goes back a view.

use serde_json::{Value, json};

use super::params::{bad, f64_opt, f64_req, point_param, point_req, say, str_param, targets};
use super::pline::poly;
use crate::own::doc::{EntityKind, entity_bounds};
use crate::own::geom::{Bounds2, PolyVertex, Vec2};
use crate::own::session::{Accept, CommandSpec, Input, Interactive, Prompt, Result, Session, Step, View, parse_distance};

pub(super) fn specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec::new("zoom", "Zoom", zoom)
            .menu(&["View", "Zoom"])
            .alias(&["z"])
            .params(
                "{mode?: extents (default) | window | previous | in | out | center | scale | object, p1?, p2? (window), center?, \
                 height? (center), factor? (scale, above 1 is nearer), handles? (object, default the selection)}",
            )
            .noundo()
            .transparent()
            .interactive(|_| Ok(Box::new(ZoomM(Ask::First)))),
        CommandSpec::new("pan", "Pan", pan)
            .menu(&["View", "Pan"])
            .alias(&["p"])
            .params("{delta: [dx, dy]} | {from, to} | {center}")
            .noundo()
            .transparent()
            .interactive(|_| Ok(Box::new(PanM(None)))),
    ]
}

fn show(s: &mut Session, v: View) -> Result<Value> {
    if s.state_mut()?.set_view(v) { Ok(Value::Null) } else { Err(say("The view can't be shown.")) }
}

fn fit(s: &mut Session, b: Bounds2) -> Result<Value> {
    if b.is_empty() {
        return Ok(Value::Null);
    }
    let v = View::showing(b, s.aspect(), 1.0);
    show(s, v)
}

fn scale(s: &mut Session, factor: f64) -> Result<Value> {
    if factor <= 0.0 {
        return Err(bad("zoom", "`factor` must be more than 0"));
    }
    let v = s.state()?.view();
    show(s, View { height: v.height / factor, ..v })
}

fn zoom(s: &mut Session, p: &Value) -> Result<Value> {
    match str_param(p, "mode").unwrap_or("extents").to_ascii_lowercase().as_str() {
        "extents" => s.zoom_extents().map(|()| Value::Null),
        "window" => {
            let window = Bounds2::new(point_req("zoom", p, "p1")?, point_req("zoom", p, "p2")?);
            fit(s, window)
        }
        "previous" => {
            let st = s.state_mut()?;
            let Some(v) = st.view_history.pop() else { return Ok(json!({ "message": "No previous view saved." })) };
            st.set_view_quiet(v);
            Ok(Value::Null)
        }
        "in" => scale(s, 2.0),
        "out" => scale(s, 0.5),
        "center" => {
            let center = point_req("zoom", p, "center")?;
            let height = f64_opt(p, "height").unwrap_or(s.state()?.view().height);
            show(s, View { center, height })
        }
        "scale" => {
            let factor = f64_req("zoom", p, "factor")?;
            scale(s, factor)
        }
        "object" => {
            let shapes = targets(s, p)?;
            let d = s.doc()?;
            let all = shapes.iter().filter_map(|h| d.entity(*h)).fold(Bounds2::EMPTY, |all, e| all.union(&entity_bounds(d, e, 0)));
            fit(s, all.expand(all.height().max(all.width()) * 0.05))
        }
        _ => Err(bad("zoom", "`mode` must be extents, window, previous, in, out, center, scale or object")),
    }
}

fn pan(s: &mut Session, p: &Value) -> Result<Value> {
    let v = s.state()?.view();
    let center = if let Some(center) = point_param(p, "center") {
        center
    } else if let Some(delta) = point_param(p, "delta") {
        v.center - delta
    } else {
        v.center - (point_req("pan", p, "to")? - point_req("pan", p, "from")?)
    };
    show(s, View { center, ..v })
}

/// "2x" or "2": nearer by that much; `None`: no factor.
fn factor(text: &str) -> Option<f64> {
    let text = text.trim().to_ascii_lowercase();
    parse_distance(text.strip_suffix('x').unwrap_or(&text)).filter(|f| *f > 0.0)
}

#[derive(Clone, Copy)]
enum Ask {
    First,
    Window(Option<Vec2>),
    Center,
    Height(Vec2),
    Scale,
}

struct ZoomM(Ask);

impl Interactive for ZoomM {
    fn name(&self) -> &'static str {
        "ZOOM"
    }
    fn prompt(&self, s: &Session) -> Prompt {
        let point = |m: &str| Prompt::new(m, Accept::POINT);
        match self.0 {
            Ask::First => Prompt::new("Specify corner of window, enter a scale factor (nX)", Accept::POINT_OR_NUMBER)
                .kw(&["Center", "Extents", "Previous", "Scale", "Window", "Object"])
                .default("Extents"),
            Ask::Window(None) => point("Specify first corner"),
            Ask::Window(Some(a)) => point("Specify opposite corner").corner(a),
            Ask::Center => point("Specify center point"),
            Ask::Height(_) => {
                let height = s.state().map_or(1.0, |st| st.view().height);
                Prompt::new("Enter magnification or height", Accept::NUMBER).default(format!("{height:.4}"))
            }
            Ask::Scale => Prompt::new("Enter a scale factor (nX)", Accept::NUMBER),
        }
    }
    fn input(&mut self, s: &mut Session, i: Input) -> Result<Step> {
        let no_factor = || say("Requires a scale factor (nX).");
        self.0 = match (self.0, i) {
            (Ask::First | Ask::Scale, Input::Text(t)) => {
                scale(s, factor(&t).ok_or_else(no_factor)?)?;
                return Ok(Step::Done);
            }
            (Ask::First, Input::Enter) => {
                s.zoom_extents()?;
                return Ok(Step::Done);
            }
            (Ask::First, Input::Keyword(k)) => match k.as_str() {
                "Window" => Ask::Window(None),
                "Center" => Ask::Center,
                "Scale" => Ask::Scale,
                mode => {
                    let said = zoom(s, &json!({ "mode": mode }))?;
                    said.get("message").and_then(Value::as_str).into_iter().for_each(|m| s.echo(m));
                    return Ok(Step::Done);
                }
            },
            (Ask::First | Ask::Window(None), Input::Point(a)) => Ask::Window(Some(a)),
            (Ask::Window(Some(a)), Input::Point(b)) => {
                fit(s, Bounds2::new(a, b))?;
                return Ok(Step::Done);
            }
            (Ask::Center, Input::Point(c)) => Ask::Height(c),
            (Ask::Height(center), i) => {
                let mut height = s.state()?.view().height;
                if let Input::Text(t) = i {
                    let given = factor(&t).ok_or_else(|| say("Requires a height or a scale factor (nX)."))?;
                    height = if t.trim().to_ascii_lowercase().ends_with('x') { height / given } else { given };
                }
                show(s, View { center, height })?;
                return Ok(Step::Done);
            }
            (_, Input::Enter) => return Ok(Step::Done),
            (ask, _) => ask,
        };
        Ok(Step::Continue)
    }
    fn preview(&self, _s: &Session, c: Vec2) -> Vec<EntityKind> {
        let Ask::Window(Some(a)) = self.0 else { return Vec::new() };
        vec![poly([a, Vec2::new(c.x, a.y), c, Vec2::new(a.x, c.y)].map(PolyVertex::new).to_vec(), true, 0.0)]
    }
}

/// The first point, once given.
struct PanM(Option<Vec2>);

impl Interactive for PanM {
    fn name(&self) -> &'static str {
        "PAN"
    }
    fn prompt(&self, _s: &Session) -> Prompt {
        match self.0 {
            None => Prompt::new("Specify base point or displacement", Accept::POINT),
            Some(a) => Prompt::new("Specify second point", Accept::POINT).base(a),
        }
    }
    fn input(&mut self, s: &mut Session, i: Input) -> Result<Step> {
        let delta = match (self.0, i) {
            (None, Input::Point(p)) => {
                self.0 = Some(p);
                return Ok(Step::Continue);
            }
            (Some(a), Input::Point(b)) => b - a,
            (Some(a), Input::Enter) => a,
            (None, Input::Enter) => return Ok(Step::Done),
            _ => return Ok(Step::Continue),
        };
        let v = s.state()?.view();
        show(s, View { center: v.center - delta, ..v })?;
        Ok(Step::Done)
    }
}
