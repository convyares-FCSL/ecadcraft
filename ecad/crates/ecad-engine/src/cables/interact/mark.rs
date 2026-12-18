//! Cable Mark: click between two cores of a cable to draw a twist (or, with `Screen`, a screen) on them; the tool stays
//! on for the next mark until Enter.

use crate::pointer::pick::{can_start, in_range, pt};
use crate::properties::forms::{R, Safe, commit, not_a_point, other, paper_guard, safely};
use cadcraft_engine::{Accept, Input, Interactive, Prompt, Session, Step};
use ecad_electrical::cables::cable_marks::{MarkSymbol, SCREEN_KEYWORD, TWIST_KEYWORD};
use ecad_electrical::commands::input::OUT_OF_RANGE;
use serde_json::json;

/// `cablemark`: the mark to draw (Twist at first) and the clicks that place it.
pub(crate) fn cablemark(s: &Session) -> R<Box<dyn Interactive>> {
    can_start(s)?;
    Ok(Box::new(Safe(CableMark { symbol: MarkSymbol::Twist })))
}

struct CableMark {
    symbol: MarkSymbol,
}

impl CableMark {
    fn word(&self) -> &'static str {
        match self.symbol {
            MarkSymbol::Twist => "twist",
            MarkSymbol::Screen => "screen",
        }
    }

    fn step(&mut self, s: &mut Session, i: Input) -> R<Step> {
        match i {
            Input::Point(q) => {
                if !in_range(q) {
                    return Err(other(OUT_OF_RANGE));
                }
                let at = pt(q);
                let r = commit(s, "cablemark", &json!({"symbol": self.word(), "at": [at.x, at.y]}))?;
                let cores: Vec<String> = r["cores"].as_array().into_iter().flatten().filter_map(|c| c.as_str().map(str::to_string)).collect();
                s.echo(format!("A {} mark on cores {}.", self.word(), cores.join(" and ")));
                Ok(Step::Continue)
            }
            Input::Keyword(w) if w == TWIST_KEYWORD => {
                self.symbol = MarkSymbol::Twist;
                Ok(Step::Continue)
            }
            Input::Keyword(w) if w == SCREEN_KEYWORD => {
                self.symbol = MarkSymbol::Screen;
                Ok(Step::Continue)
            }
            Input::Enter | Input::Cancel => Ok(Step::Done),
            Input::Text(t) => Err(not_a_point(&t)),
            _ => Ok(Step::Continue),
        }
    }
}

impl Interactive for CableMark {
    fn name(&self) -> &'static str {
        "CABLEMARK"
    }
    fn prompt(&self, _s: &Session) -> Prompt {
        let mut p = Prompt::new(
            match self.symbol {
                MarkSymbol::Twist => "Click between the two cores the twist crosses",
                MarkSymbol::Screen => "Click between the two cores the screen goes round",
            },
            Accept::POINT,
        );
        p.keywords = vec![TWIST_KEYWORD.into(), SCREEN_KEYWORD.into()];
        p
    }
    fn input(&mut self, s: &mut Session, i: Input) -> R<Step> {
        paper_guard(s, &i)?;
        safely(s, "cablemark", |s| self.step(s, i))
    }
}
