//! Not used by clicks: each click on a connection point marks it not used, or takes the mark off, until Enter.

use crate::pointer::pick::{can_start, capture_at, connection_point_for, in_range, read};
use crate::pointer::preview::{ATTACHED_ACI, capture_preview, capture_says};
use crate::properties::forms::{R, Safe, commit, not_a_point, other, safely};
use ecad_canvas::doc::Entity;
use ecad_canvas::geom::Vec2;
use ecad_canvas::{Accept, Input, Interactive, Prompt, Says, Session, Step};
use ecad_electrical::commands::input::OUT_OF_RANGE;
use serde_json::json;

const NO_POINT: &str = "No connection point there. Move onto a connection point until the green ring shows.";

/// `pointnotused`: click connection points; repeat until Enter.
pub(crate) fn pointnotused(s: &Session) -> R<Box<dyn Interactive>> {
    can_start(s)?;
    Ok(Box::new(Safe(NotUsedForm)))
}

struct NotUsedForm;

impl NotUsedForm {
    fn step(s: &mut Session, i: Input) -> R<Step> {
        match i {
            Input::Point(p) if !in_range(p) => Err(other(OUT_OF_RANGE)),
            Input::Point(p) => {
                let (t, _, name) = connection_point_for(s, p).ok_or_else(|| other(NO_POINT))?;
                let (device, point, marked) = read(s, |proj, _| {
                    let doc = proj.ledger.document();
                    let x = doc.connection_points().get(&t).ok_or_else(|| crate::ProjectError::refused(NO_POINT))?;
                    let c = x.device().ok_or_else(|| crate::ProjectError::refused("That point belongs to no device."))?;
                    Ok((c.hex(), ecad_electrical::devices::merge::label_of(doc, t), x.not_used))
                })
                .map_err(other)?;
                commit(s, "pointnotused", &json!({"device": device, "point": point, "not_used": !marked}))?;
                s.echo(if marked { format!("{name} is no longer marked not used.") } else { format!("{name} is marked not used.") });
                Ok(Step::Continue)
            }
            Input::Enter => Ok(Step::Done),
            Input::Text(t) => Err(not_a_point(&t)),
            _ => Ok(Step::Continue),
        }
    }
}

impl Interactive for NotUsedForm {
    fn name(&self) -> &'static str {
        "POINTNOTUSED"
    }
    fn prompt(&self, _s: &Session) -> Prompt {
        Prompt::new("Select connection point to mark not used, or a marked one to clear it", Accept::POINT)
    }
    fn input(&mut self, s: &mut Session, i: Input) -> R<Step> {
        safely(s, "pointnotused", |s| Self::step(s, i))
    }
    fn says(&self, s: &Session, cursor: Vec2) -> Option<Says> {
        capture_says(s, cursor)
    }
    /// The connection point a click would mark.
    fn preview_objects(&self, s: &Session, cursor: Vec2) -> Vec<Entity> {
        capture_at(s, cursor).map(|c| capture_preview(s, &c, ATTACHED_ACI)).unwrap_or_default()
    }
}
