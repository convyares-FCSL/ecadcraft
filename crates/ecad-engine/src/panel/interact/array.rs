//! `panelarray` by clicks: pick a rail, trunking run, cut-out or fitted plate, then type how many columns and rows and how far apart.
//!
//! # Semantics
//! The counts have the picked one among them. The spacing is asked for only the way there is more than one, in face
//! millimetres. Nothing is written before the last answer; Esc at any step writes nothing.

use ecad_canvas::{Accept, Input, Interactive, Prompt, Session, Step};
use ecad_electrical::panel::commands::{MAX_ACROSS, not_copied};
use ecad_model::PanelItemId;
use serde_json::json;

use super::PanelPage;
use super::footprints::{Picked, pick_at};
use crate::pointer::pick::{can_start, read};
use crate::properties::forms::{R, Safe, commit, other, safely};

/// `panelarray`: the click-based form.
pub(crate) fn panelarray(s: &Session) -> R<Box<dyn Interactive>> {
    can_start(s)?;
    let page = PanelPage::open(s, super::NOT_PANEL_PAGE)?;
    Ok(Box::new(Safe(ArrayForm { page, asks: Asks::Item })))
}

/// What the form asks for next, with what it knows by then.
#[derive(Clone, Copy)]
enum Asks {
    Item,
    Columns(PanelItemId),
    Rows(PanelItemId, u16),
    Across(PanelItemId, u16, u16),
    Up(PanelItemId, u16, u16, f64),
}

struct ArrayForm {
    page: PanelPage,
    asks: Asks,
}

/// A count typed: 1 with nothing typed.
fn count(text: &str) -> R<u16> {
    let t = text.trim();
    let n = if t.is_empty() { Some(1) } else { t.parse::<u16>().ok() };
    n.filter(|n| (1..=MAX_ACROSS).contains(n)).ok_or_else(|| other(format!("Type a number from 1 to {MAX_ACROSS}.")))
}

/// A spacing typed, in mm.
fn spacing(text: &str) -> R<f64> {
    let t = text.trim().trim_end_matches("mm").trim_end();
    t.parse::<f64>().ok().filter(|v| v.is_finite() && *v != 0.0).ok_or_else(|| other("Type how far apart in mm, e.g. 60."))
}

impl ArrayForm {
    /// The next question after both counts: the first spacing there is a need for.
    fn counted(&mut self, item: PanelItemId, columns: u16, rows: u16) -> R<Step> {
        self.asks = match (columns, rows) {
            (1, 1) => {
                self.asks = Asks::Columns(item);
                return Err(other("One row of one column is what is there already: give more columns or rows."));
            }
            (1, _) => Asks::Up(item, columns, rows, 0.0),
            _ => Asks::Across(item, columns, rows),
        };
        Ok(Step::Continue)
    }

    fn make(&self, s: &mut Session, item: PanelItemId, (columns, rows): (u16, u16), spacing: [f64; 2]) -> R<Step> {
        if let Err(e) = commit(s, "panelarray", &json!({"item": item.hex(), "rows": rows, "columns": columns, "spacing": spacing})) {
            s.echo(e.to_string());
            return Ok(Step::Continue);
        }
        Ok(Step::Done)
    }

    fn pick(&mut self, s: &Session, p: ecad_canvas::geom::Vec2) -> R<Step> {
        let Picked::Item(id, ..) = pick_at(s, &self.page, p)? else {
            return Err(other("A device is copied one at a time, each a new device: use Copy."));
        };
        let why = read(s, |pr, _| Ok(pr.ledger.document().panel_items().get(&id).and_then(|it| not_copied(&it.kind)))).map_err(other)?;
        match why {
            Some(why) => Err(other(why)),
            None => {
                self.asks = Asks::Columns(id);
                Ok(Step::Continue)
            }
        }
    }

    fn answer(&mut self, s: &mut Session, text: &str) -> R<Step> {
        match self.asks {
            Asks::Item => Ok(Step::Done),
            Asks::Columns(item) => {
                self.asks = Asks::Rows(item, count(text)?);
                Ok(Step::Continue)
            }
            Asks::Rows(item, columns) => {
                let rows = count(text)?;
                self.counted(item, columns, rows)
            }
            Asks::Across(item, columns, rows) => {
                let across = spacing(text)?;
                if rows == 1 {
                    return self.make(s, item, (columns, rows), [across, 0.0]);
                }
                self.asks = Asks::Up(item, columns, rows, across);
                Ok(Step::Continue)
            }
            Asks::Up(item, columns, rows, across) => {
                let up = spacing(text)?;
                self.make(s, item, (columns, rows), [across, up])
            }
        }
    }

    fn step(&mut self, s: &mut Session, i: Input) -> R<Step> {
        match i {
            Input::Cancel => Ok(Step::Cancel),
            Input::Point(p) if matches!(self.asks, Asks::Item) => self.pick(s, p),
            Input::Enter => self.answer(s, ""),
            Input::Text(t) | Input::Keyword(t) => self.answer(s, &t),
            _ => Ok(Step::Continue),
        }
    }
}

impl Interactive for ArrayForm {
    fn name(&self) -> &'static str {
        "PANELARRAY"
    }
    fn prompt(&self, _s: &Session) -> Prompt {
        match self.asks {
            Asks::Item => Prompt::new("Pick a rail, trunking run, cut-out or fitted plate to array", Accept::POINT),
            Asks::Columns(_) => Prompt::new("How many columns, with this one <1>", Accept::TEXT).default("1".to_string()),
            Asks::Rows(..) => Prompt::new("How many rows, with this one <1>", Accept::TEXT).default("1".to_string()),
            Asks::Across(..) => Prompt::new("Column spacing in mm, from one to the next (minus goes left)", Accept::TEXT),
            Asks::Up(..) => Prompt::new("Row spacing in mm, from one to the next (minus goes down)", Accept::TEXT),
        }
    }
    fn input(&mut self, s: &mut Session, i: Input) -> R<Step> {
        safely(s, "panelarray", |s| self.step(s, i))
    }
}
