//! FILL: fills closed shapes with one colour, lines or dots, or takes their fill away.

use serde_json::{Value, json};

use super::params::{bad, hex, say, size_param, str_param, targets};
use super::select::is_locked;
use super::then::{SelectThen, Then, finished};
use crate::own::doc::color::{Color, Rgb};
use crate::own::doc::{Fill, FillPattern, Handle, MIN_SPACING};
use crate::own::session::{Accept, CommandSpec, Input, Prompt, Result, Session, Step};

/// How far apart lines and dots are when nobody says.
const SPACING: f64 = 2.5;
/// What a solid fill is when nobody says: light enough to read text over.
const LIGHT_GREY: Color = Color::True(Rgb(217, 217, 217));
/// What lines and dots are: a text between them stays readable.
const GREY: Color = Color::True(Rgb(140, 140, 140));
const KINDS: [&str; 4] = ["None", "Solid", "Lines", "Dots"];

pub(super) fn specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec::new("fill", "Fill", run)
            .menu(&["Draw", "Fill"])
            .params(
                "{handles? (default: selection), fill: none|solid|lines|dots, color? (default: light grey for solid, else grey), \
                 spacing? (millimetres on the page between lines or dots, default 2.5)} → {handles: the filled shapes}. Closed polylines and circles",
            )
            .interactive(|_| Ok(Box::new(SelectThen::new(Filling)))),
    ]
}

/// The fill called `kind`: `Some(None)` is none, `None` a word that is no fill.
fn named(kind: &str, color: Option<Color>, spacing: f64) -> Option<Option<Fill>> {
    let pattern = match kind.to_ascii_lowercase().as_str() {
        "none" => return Some(None),
        "solid" => FillPattern::Solid,
        "lines" => FillPattern::Lines { spacing },
        "dots" => FillPattern::Dots { spacing },
        _ => return None,
    };
    let usual = if pattern == FillPattern::Solid { LIGHT_GREY } else { GREY };
    Some(Some(Fill { pattern, color: color.unwrap_or(usual), in_place: false }))
}

/// Gives the shapes the fill, and tells which took it.
fn give(s: &mut Session, shapes: &[Handle], fill: Option<Fill>) -> Result<Vec<Handle>> {
    let d = s.doc_mut()?;
    let takes = |h: &Handle| d.entity(*h).is_some_and(|e| e.kind.takes_fill()) && !is_locked(d, *h);
    let taken: Vec<Handle> = shapes.iter().copied().filter(takes).collect();
    if taken.is_empty() {
        return Err(say("Only a closed polyline or a circle can be filled."));
    }
    taken.iter().try_for_each(|h| {
        d.modify_entity(*h, |e| {
            // A shape in front stays in front.
            let in_place = e.kind.fill().is_some_and(|was| was.in_place);
            e.kind.set_fill(fill.map(|f| Fill { in_place, ..f }));
        })
    })?;
    Ok(taken)
}

fn run(s: &mut Session, p: &Value) -> Result<Value> {
    let shapes = targets(s, p)?;
    let color = match str_param(p, "color") {
        Some(c) => Some(Color::parse(c).ok_or_else(|| bad("fill", format!("`color`: `{c}` is not a colour")))?),
        None => None,
    };
    let spacing = size_param("fill", p, "spacing", false)?.unwrap_or(SPACING);
    if spacing < MIN_SPACING {
        return Err(bad("fill", format!("`spacing` must be {MIN_SPACING} or more")));
    }
    let fill = str_param(p, "fill").and_then(|kind| named(kind, color, spacing));
    let fill = fill.ok_or_else(|| bad("fill", "`fill` must be none, solid, lines or dots"))?;
    Ok(json!({ "handles": hex(&give(s, &shapes, fill)?) }))
}

struct Filling;

impl Then for Filling {
    fn name(&self) -> &'static str {
        "FILL"
    }
    fn prompt(&self, _s: &Session) -> Prompt {
        Prompt::new("Enter a fill", Accept::KEYWORD).kw(&KINDS).default("Solid")
    }
    fn input(&mut self, s: &mut Session, shapes: &[Handle], i: Input) -> Result<Step> {
        let kind = match i {
            Input::Keyword(k) => k,
            Input::Enter => "Solid".to_owned(),
            _ => return Ok(Step::Continue),
        };
        let fill = named(&kind, None, SPACING).ok_or_else(|| say("Enter None, Solid, Lines or Dots."))?;
        give(s, shapes, fill)?;
        finished(s)
    }
}
