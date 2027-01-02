//! Cable Mark: click between two cores of a cable to draw a twist on them, or with `Screen` a screen round their pair or
//! group, or with `All cores` one round every core there; the tool stays on for the next mark until Enter.

use crate::pointer::pick::{can_start, in_range, pt};
use crate::properties::forms::{R, Safe, commit, not_a_point, other, safely};
use ecad_canvas::{Accept, Input, Interactive, Prompt, Session, Step};
use ecad_electrical::cables::cable_marks::{ALL_KEYWORD, MarkSymbol, SCREEN_KEYWORD, SCREEN_PIECES, TWIST_KEYWORD};
use ecad_electrical::commands::input::OUT_OF_RANGE;
use serde_json::json;

/// `cablemark`: the mark to draw (Twist at first) and the clicks that place it.
pub(crate) fn cablemark(s: &Session) -> R<Box<dyn Interactive>> {
    can_start(s)?;
    Ok(Box::new(Safe(CableMark { symbol: MarkSymbol::Twist, all: false })))
}

struct CableMark {
    symbol: MarkSymbol,
    /// The screen goes round every core of the cable there.
    all: bool,
}

impl CableMark {
    fn word(&self) -> &'static str {
        ecad_model::Word::word(self.symbol.key())
    }

    fn step(&mut self, s: &mut Session, i: Input) -> R<Step> {
        match i {
            Input::Point(q) => {
                if !in_range(q) {
                    return Err(other(OUT_OF_RANGE));
                }
                let at = pt(q);
                let r = commit(s, "cablemark", &json!({"symbol": self.word(), "at": [at.x, at.y], "all": self.all}))?;
                let cores: Vec<String> = r["cores"].as_array().into_iter().flatten().filter_map(|c| c.as_str().map(str::to_string)).collect();
                s.echo(format!("A {} mark on cores {}.", self.word(), ecad_electrical::cables::commands::cables::and_list(&cores)));
                Ok(Step::Continue)
            }
            Input::Keyword(w) if w == TWIST_KEYWORD => {
                (self.symbol, self.all) = (MarkSymbol::Twist, false);
                Ok(Step::Continue)
            }
            Input::Keyword(w) if w == SCREEN_KEYWORD || w == ALL_KEYWORD => {
                (self.symbol, self.all) = (MarkSymbol::Screen, w == ALL_KEYWORD);
                Ok(Step::Continue)
            }
            Input::Keyword(w) => {
                if let Some((_, piece)) = SCREEN_PIECES.iter().find(|(word, _)| w == *word) {
                    (self.symbol, self.all) = (*piece, false);
                }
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
            match (self.symbol, self.all) {
                (MarkSymbol::Twist, _) => "Click between the two cores the twist crosses",
                (MarkSymbol::Screen, false) => "Click between two cores of the pair or group the screen goes round",
                (MarkSymbol::Screen, true) => "Click between two cores of the cable the screen goes round",
                (MarkSymbol::ScreenStart | MarkSymbol::ScreenMiddle | MarkSymbol::ScreenEnd | MarkSymbol::ScreenEarth, _) => {
                    "Click between the two cores this piece of the screen goes round"
                }
            },
            Accept::POINT,
        );
        p.keywords =
            [TWIST_KEYWORD, SCREEN_KEYWORD, ALL_KEYWORD].into_iter().chain(SCREEN_PIECES.iter().map(|(word, _)| *word)).map(Into::into).collect();
        p
    }
    fn input(&mut self, s: &mut Session, i: Input) -> R<Step> {
        safely(s, "cablemark", |s| self.step(s, i))
    }
}
