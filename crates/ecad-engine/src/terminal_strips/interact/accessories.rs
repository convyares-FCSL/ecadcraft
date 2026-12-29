//! The interactive forms: Strip Accessory and Jumper. Like
//! every ECAD form they only collect and resolve values; each commit runs the command's JSON form
//! (`accessory`, `jumperbar`).

use ecad_canvas::doc::EntityKind;
use ecad_canvas::geom::Vec2;
use ecad_canvas::{Accept, Input, Interactive, Prompt, Session, Step};
use ecad_model::{ConnectionPointId, DeviceId, Pt};
use serde_json::{Value, json};

use crate::pointer::pick::{can_start, connection_point_for, in_range, pt, read, v2};
use crate::pointer::preview::line_kind;
use crate::properties::forms::{R, Safe, commit, other, safely};
use ecad_electrical::commands::input::OUT_OF_RANGE;
use ecad_electrical::terminal_strips;
use ecad_electrical::terminal_strips::connection_point_words;

/// A picked terminal: its strip, its label and where it is drawn.
fn picked(s: &Session, p: Vec2) -> R<(ConnectionPointId, DeviceId, String, Pt)> {
    if !in_range(p) {
        return Err(other(OUT_OF_RANGE));
    }
    let Some((t, at, _)) = connection_point_for(s, p) else {
        return Err(other("No terminal there. Click a terminal of a strip (its ring)."));
    };
    let found = read(s, |p, _| {
        let doc = p.ledger.document();
        Ok(terminal_strips::strip_of_connection_point(doc, t).map(|c| (c, ecad_electrical::terminal_strips::terminal_blocks::position_label(doc, t))))
    })
    .ok()
    .flatten();
    let Some((c, label)) = found else {
        return Err(other("That connection point is not on a terminal strip. Click a terminal of a strip."));
    };
    Ok((t, c, label, at))
}

// ---------------------------------------------------------------- Strip Accessory

/// `accessory`: a terminal (or Start/End), then the item; repeats until Enter or Esc.
pub(crate) fn accessory(s: &Session) -> R<Box<dyn Interactive>> {
    can_start(s)?;
    Ok(Box::new(Safe(StripAccessory { at: None, last_strip: None, naming: false })))
}

struct StripAccessory {
    /// The strip, the place (`start`, `end` or a label), its words and where to put the base.
    at: Option<(DeviceId, String, String, Option<Pt>)>,
    last_strip: Option<(DeviceId, String)>,
    /// Custom was chosen: the next text is its name.
    naming: bool,
}

/// What the items that are short forms are called.
const NAMES: [(&str, &str); 6] = [
    ("Endplate", "End plate"),
    ("endStop", "End stop"),
    ("Label", "Strip label"),
    ("Testplug", "Test plug"),
    ("shieldClamp", "Shield clamp"),
    ("cUstom", "Custom"),
];
const ITEMS: [&str; 9] = ["Partition", "Endplate", "endStop", "Marker", "Label", "Testplug", "shieldClamp", "cUstom", "Remove"];

impl StripAccessory {
    fn place(&mut self, s: &mut Session, word: &str) -> R<Step> {
        let Some((c, at, _, _)) = self.at.clone() else { return Ok(Step::Continue) };
        let w = word.trim().to_ascii_lowercase();
        let gap = at != "start" && at != "end";
        let params: Value = match w.as_str() {
            "" | "p" | "partition" => json!({"strip": c.hex(), "at": at, "add": ["partition"]}),
            "e" | "endplate" | "end_plate" => json!({"strip": c.hex(), "at": at, "add": ["end_plate"]}),
            "s" | "endstop" | "end_stop" | "stop" => json!({"strip": c.hex(), "at": at, "add": ["end_stop"]}),
            "t" | "testplug" | "test_plug" => json!({"strip": c.hex(), "at": at, "add": ["test_plug"]}),
            "c" | "shieldclamp" | "shield_clamp" => json!({"strip": c.hex(), "at": at, "add": ["shield_clamp"]}),
            "u" | "custom" => {
                self.naming = true;
                return Ok(Step::Continue);
            }
            "l" | "label" => json!({"strip": c.hex(), "at": at, "add": ["strip_label"]}),
            "m" | "marker" if gap => json!({"strip": c.hex(), "at": at, "on": true, "items": ["marker"]}),
            "m" | "marker" => return Err(other("A marker goes on a terminal; pick a terminal, not Start or End.")),
            "r" | "remove" => {
                let doc_items = read(s, |p, _| {
                    let doc = p.ledger.document();
                    use ecad_electrical::terminal_strips::accessories::Spot;
                    let spot = match at.as_str() {
                        "start" => Spot::Start,
                        "end" => Spot::End,
                        l => Spot::After(l.to_string()),
                    };
                    let order = ecad_electrical::terminal_strips::accessories::positions(doc, c);
                    Ok(ecad_electrical::terminal_strips::strip_of(doc, c).map(|x| spot.items(x, &order)).unwrap_or_default())
                })
                .unwrap_or_default();
                match doc_items.last().map(ToString::to_string) {
                    Some(last) => json!({"strip": c.hex(), "at": at, "remove": [last]}),
                    None => json!({"strip": c.hex(), "at": at, "on": true, "items": null}),
                }
            }
            _ => {
                return Err(other(format!(
                    "\"{}\" is not an accessory. Choose Partition, Endplate, endStop, Marker, Label, Testplug, shieldClamp, cUstom or Remove.",
                    word.trim()
                )));
            }
        };
        commit(s, "accessory", &params)?;
        self.last_strip = Some((c, String::new()));
        self.at = None;
        Ok(Step::Continue)
    }

    /// One of a name of its own.
    fn place_named(&mut self, s: &mut Session, name: &str) -> R<Step> {
        let Some((c, at, _, _)) = self.at.clone() else { return Ok(Step::Continue) };
        commit(s, "accessory", &json!({"strip": c.hex(), "at": at, "add": [format!("custom:{name}")]}))?;
        self.last_strip = Some((c, String::new()));
        self.at = None;
        self.naming = false;
        Ok(Step::Continue)
    }

    fn step(&mut self, s: &mut Session, i: Input) -> R<Step> {
        if self.naming {
            return match i {
                Input::Keyword(k) | Input::Text(k) if !k.trim().is_empty() => self.place_named(s, k.trim()),
                _ => Ok(Step::Continue),
            };
        }
        if self.at.is_some() {
            return match i {
                Input::Keyword(k) | Input::Text(k) => self.place(s, &k),
                Input::Enter => self.place(s, ""),
                _ => Ok(Step::Continue),
            };
        }
        match i {
            Input::Point(p) => {
                let (t, c, label, at) = picked(s, p)?;
                let words = read(s, |p, _| Ok(connection_point_words(p.ledger.document(), t))).unwrap_or_default();
                self.at = Some((c, label, words, Some(at)));
                Ok(Step::Continue)
            }
            Input::Keyword(k) if k.eq_ignore_ascii_case("start") || k.eq_ignore_ascii_case("end") => {
                let Some((c, _)) = self.last_strip.clone() else {
                    return Err(other("Pick a terminal first, so the tool knows the strip; then Start or End act on its ends."));
                };
                let tag = read(s, |p, _| Ok(ecad_electrical::devices::tags::tag_words(p.ledger.document(), c))).unwrap_or_default();
                let at = k.to_ascii_lowercase();
                self.at = Some((c, at.clone(), format!("{at} of {tag}"), None));
                Ok(Step::Continue)
            }
            Input::Enter => Ok(Step::Done),
            Input::Text(t) => Err(crate::properties::forms::not_a_point(&t)),
            _ => Ok(Step::Continue),
        }
    }
}

impl Interactive for StripAccessory {
    fn name(&self) -> &'static str {
        "ACCESSORY"
    }
    fn prompt(&self, _s: &Session) -> Prompt {
        match &self.at {
            Some((_, _, w, _)) if self.naming => Prompt::new(format!("Name of the accessory at {w}"), Accept::TEXT),
            None => Prompt::new("Select terminal", Accept::POINT).kw(&["Start", "End"]),
            Some((_, _, w, base)) => {
                let p = Prompt::new(format!("Accessory at {w} <Partition>"), Accept::TEXT).kw(&ITEMS).named(&NAMES);
                match base {
                    Some(b) => p.base(v2(*b)),
                    None => p,
                }
            }
        }
    }
    fn input(&mut self, s: &mut Session, i: Input) -> R<Step> {
        safely(s, "accessory", |s| self.step(s, i))
    }
    /// The mark beside the terminal: a short bar across it.
    fn preview(&self, _s: &Session, _cursor: Vec2) -> Vec<EntityKind> {
        let Some((_, _, _, Some(b))) = &self.at else { return Vec::new() };
        vec![line_kind(Pt::new(b.x - 3.0, b.y - 2.5), Pt::new(b.x + 3.0, b.y - 2.5))]
    }
}

// ---------------------------------------------------------------- Jumper

/// `jumperbar`: a terminal (one already in a jumper bar extends it), then the next terminals; ranges
/// between picks unless Skip; Hide makes or leaves the jumper bar hidden (it joins its positions, not drawn); Enter writes one transaction, Esc nothing.
pub(crate) fn jumper(s: &Session) -> R<Box<dyn Interactive>> {
    can_start(s)?;
    Ok(Box::new(Safe(Jumper { strip: None, extend: None, picks: Vec::new(), typed: Vec::new(), skip: false, hide: false })))
}

struct Jumper {
    strip: Option<(DeviceId, String)>,
    /// The jumper bar the first pick extends.
    extend: Option<u32>,
    picks: Vec<(ConnectionPointId, String, Pt)>,
    /// Labels typed at the prompt (positions on other pages).
    typed: Vec<String>,
    skip: bool,
    /// Hide: the jumper bar joins its positions but is not drawn.
    hide: bool,
}

impl Jumper {
    fn finish(&mut self, s: &mut Session) -> R<Step> {
        let Some((c, _)) = self.strip.clone() else { return Ok(Step::Done) };
        let picks: Vec<String> = self.picks.iter().map(|(t, _, _)| t.hex()).collect();
        let r = match self.extend {
            Some(n) => {
                // The new positions: ranges between consecutive picks, as a make would take them.
                let mut add: Vec<String> = Vec::new();
                let order = read(s, |p, _| Ok(ecad_electrical::terminal_strips::accessories::positions(p.ledger.document(), c))).unwrap_or_default();
                let mut prev: Option<&String> = None;
                for (_, l, _) in &self.picks {
                    match (prev, self.skip) {
                        (Some(a), false) => {
                            let (i, j) = (order.iter().position(|o| o == a), order.iter().position(|o| o == l));
                            if let (Some(i), Some(j)) = (i, j) {
                                add.extend(order.get(i.min(j)..=i.max(j)).unwrap_or_default().iter().cloned());
                            }
                        }
                        _ => add.push(l.clone()),
                    }
                    prev = Some(l);
                }
                add.extend(self.typed.iter().cloned());
                let mut params = json!({"jumper_bar": {"strip": c.hex(), "n": n}, "add": add.join(",")});
                if self.hide {
                    params["shown"] = json!(false);
                }
                commit(s, "jumperbar", &params)
            }
            None => {
                let mut params = json!({"strip": c.hex(), "connection_points": picks, "skip": self.skip});
                if !self.typed.is_empty() {
                    params["positions"] = json!(self.typed.join(","));
                }
                if self.hide {
                    params["shown"] = json!(false);
                }
                commit(s, "jumperbar", &params)
            }
        };
        r.map(|_| Step::Done)
    }

    fn step(&mut self, s: &mut Session, i: Input) -> R<Step> {
        match i {
            Input::Point(p) => {
                let (t, c, label, at) = picked(s, p)?;
                match &self.strip {
                    None => {
                        let found = read(s, |p, _| {
                            let doc = p.ledger.document();
                            let tag = ecad_electrical::devices::tags::tag_words(doc, c);
                            let n = ecad_electrical::terminal_strips::strip_of(doc, c).and_then(|x| {
                                let (item, _) = x.blocks().find(|(_, b)| b.label.as_str() == label)?;
                                x.jumper_bars.iter().find(|(_, j)| j.ends.iter().any(|e| e.item == item)).map(|(n, _)| *n)
                            });
                            Ok((tag, n))
                        })
                        .unwrap_or_default();
                        self.strip = Some((c, found.0));
                        self.extend = found.1;
                    }
                    Some((sc, tag)) if *sc != c => {
                        let w = read(s, |p, _| Ok(connection_point_words(p.ledger.document(), t))).unwrap_or_default();
                        return Err(other(format!(
                            "{w} is on another strip; a jumper bar stays on one strip. Pick a terminal of {tag}, or Enter to finish."
                        )));
                    }
                    Some(_) => {}
                }
                if !self.picks.iter().any(|(x, _, _)| *x == t) {
                    self.picks.push((t, label, at));
                }
                Ok(Step::Continue)
            }
            Input::Keyword(k) if k.eq_ignore_ascii_case("skip") => {
                self.skip = !self.skip;
                Ok(Step::Continue)
            }
            Input::Keyword(k) if k.eq_ignore_ascii_case("hide") => {
                self.hide = !self.hide;
                Ok(Step::Continue)
            }
            Input::Keyword(k) if k.eq_ignore_ascii_case("undo") => {
                if self.typed.pop().is_none() {
                    self.picks.pop();
                }
                if self.picks.is_empty() && self.typed.is_empty() {
                    self.strip = None;
                    self.extend = None;
                }
                Ok(Step::Continue)
            }
            Input::Text(t) if self.strip.is_some() => {
                let p = ecad_model::connectivity::jumper_bars::parse(&t).map_err(other)?;
                self.typed.extend(p.0.iter().map(|item| item.text()));
                Ok(Step::Continue)
            }
            Input::Text(t) => Err(crate::properties::forms::not_a_point(&t)),
            Input::Enter => self.finish(s),
            _ => Ok(Step::Continue),
        }
    }
}

impl Interactive for Jumper {
    fn name(&self) -> &'static str {
        "JUMPERBAR"
    }
    fn prompt(&self, _s: &Session) -> Prompt {
        match (&self.strip, self.picks.last()) {
            (Some((_, tag)), Some((_, _, at))) => {
                let mode = match (self.skip, self.hide) {
                    (true, true) => " (Skip on, Hide on)",
                    (true, false) => " (Skip on)",
                    (false, true) => " (Hide on)",
                    (false, false) => "",
                };
                Prompt::new(format!("Next terminal of {tag}{mode} (Enter finishes)"), Accept { text: true, ..Accept::POINT })
                    .kw(&["Skip", "Hide", "Undo"])
                    .base(v2(*at))
            }
            _ => {
                let mode = if self.hide { " (Hide on)" } else { "" };
                Prompt::new(format!("Select first terminal{mode}"), Accept::POINT).kw(&["Skip", "Hide"])
            }
        }
    }
    fn input(&mut self, s: &mut Session, i: Input) -> R<Step> {
        safely(s, "jumperbar", |s| self.step(s, i))
    }
    /// The jumper bar as picked so far, and a rubber band to the terminal under the cursor (else the
    /// cursor).
    fn preview(&self, s: &Session, cursor: Vec2) -> Vec<EntityKind> {
        let Some((_, _, last)) = self.picks.last() else { return Vec::new() };
        if !in_range(cursor) {
            return Vec::new();
        }
        let mut out: Vec<EntityKind> = self.picks.windows(2).filter_map(|w| Some(line_kind(w.first()?.2, w.get(1)?.2))).collect();
        let b = connection_point_for(s, cursor).map_or(pt(cursor), |(_, at, _)| at);
        out.push(line_kind(*last, b));
        out
    }
}
