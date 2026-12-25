// Adapted from CADCraft, Copyright (c) 2026 ArtCraft Team and the CADCraft contributors, MIT OR Apache-2.0.
//! TEXT, NOTE, which is one text of several lines, and TEXTEDIT, which changes what a text says.

use serde_json::{Value, json};

use super::params::{bad, f64_opt, made, point_req, say, str_param, targets};
use super::select::is_locked;
use crate::own::doc::{EntityKind, HAlign, Handle, Text, VAlign};
use crate::own::geom::{PI, Vec2};
use crate::own::session::{Accept, CommandSpec, Input, Interactive, Prompt, Result, Session, Step, from_degrees, parse_angle, parse_distance};

pub(super) fn specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec::new("text", "Text", run)
            .menu(&["Draw", "Text"])
            .alias(&["dt", "dtext"])
            .params("{at, text (\\n starts a new line), height?, rotation? (degrees), justify?: L|C|R|M|TL|TC|TR|ML|MC|MR|BL|BC|BR}")
            .interactive(|_| Ok(Box::new(TextM { justify: LEFT, asks_justify: false, step: At::Start, lines: 0, note: None }))),
        CommandSpec::new("note", "Note", run)
            .menu(&["Draw", "Note"])
            .params("{at, text (\\n starts a new line), height?, rotation? (degrees), justify?: as for text}")
            .interactive(|_| Ok(Box::new(TextM { justify: LEFT, asks_justify: false, step: At::Start, lines: 0, note: Some(None) }))),
        CommandSpec::new("textedit", "Edit Text...", run_edit)
            .menu(&["Modify", "Edit Text..."])
            .alias(&["ed", "ddedit"])
            .params("{handle, text (\\n starts a new line)}")
            .interactive(|_| Ok(Box::new(TextEditM::default()))),
    ]
}

/// Which point of the text is where it is placed.
type Justify = (HAlign, VAlign);
const LEFT: Justify = (HAlign::Left, VAlign::Baseline);
/// The words for it, as offered.
const JUSTIFY: [&str; 13] = ["Left", "Center", "Right", "Middle", "TL", "TC", "TR", "ML", "MC", "MR", "BL", "BC", "BR"];

fn justify(word: &str) -> Option<Justify> {
    let word = word.to_ascii_uppercase();
    let along = |c: Option<char>| match c {
        Some('L') => Some(HAlign::Left),
        Some('C') => Some(HAlign::Center),
        Some('R') => Some(HAlign::Right),
        _ => None,
    };
    let across = |c: char| match c {
        'T' => Some(VAlign::Top),
        'M' => Some(VAlign::Middle),
        'B' => Some(VAlign::Bottom),
        _ => None,
    };
    match word.as_str() {
        "L" | "LEFT" => Some(LEFT),
        "C" | "CENTER" => Some((HAlign::Center, VAlign::Baseline)),
        "R" | "RIGHT" => Some((HAlign::Right, VAlign::Baseline)),
        "M" | "MIDDLE" => Some((HAlign::Middle, VAlign::Baseline)),
        word if word.len() == 2 => word.chars().next().and_then(across).and_then(|v| Some((along(word.chars().nth(1))?, v))),
        _ => None,
    }
}

/// A text in the drawing's current style, which also says whether it is mirrored.
fn text(s: &Session, at: Vec2, value: &str, height: f64, rotation: f64, (halign, valign): Justify) -> Result<EntityKind> {
    let d = s.doc()?;
    let style = d.current_text_style();
    let (backwards, upside_down) = d.text_style(&style).map_or((false, false), |t| (t.backwards, t.upside_down));
    let insert = at.to3(0.0);
    let align_pt = ((halign, valign) != LEFT).then_some(insert);
    let value = value.into();
    Ok(EntityKind::Text(Text {
        insert,
        align_pt,
        height,
        value,
        rotation,
        width_factor: 1.0,
        oblique: 0.0,
        style,
        halign,
        valign,
        backwards,
        upside_down,
    }))
}

/// The height of the last text.
fn last_height(s: &Session) -> Result<f64> {
    Ok(s.doc()?.header.f64("TEXTSIZE", 0.2))
}

fn run(s: &mut Session, p: &Value) -> Result<Value> {
    let at = point_req("text", p, "at")?;
    let value = str_param(p, "text").ok_or_else(|| bad("text", "`text` is required"))?;
    let height = f64_opt(p, "height").map_or_else(|| last_height(s), Ok)?;
    if height <= 0.0 {
        return Err(bad("text", "height must be positive"));
    }
    let justify = justify(str_param(p, "justify").unwrap_or("L")).ok_or_else(|| bad("text", "unknown justification"))?;
    let made_of = text(s, at, value, height, from_degrees(f64_opt(p, "rotation").unwrap_or(0.0)), justify)?;
    made(s.add_entity(made_of)?)
}

/// What TEXT asks for next, with what it was given.
#[derive(Clone, Copy)]
enum At {
    Start,
    Height(Vec2),
    Rotation(Vec2, f64),
    Words { at: Vec2, height: f64, rotation: f64 },
}

struct TextM {
    justify: Justify,
    asks_justify: bool,
    step: At,
    /// How many were typed: each goes under the last.
    lines: usize,
    /// NOTE: the lines are one text, this one once the first is typed.
    note: Option<Option<Handle>>,
}

impl Interactive for TextM {
    fn name(&self) -> &'static str {
        if self.note.is_some() { "NOTE" } else { "TEXT" }
    }
    fn begin(&mut self, s: &mut Session) -> Result<Step> {
        let style = s.doc()?.current_text_style();
        let height = last_height(s)?;
        s.echo(format!("Current text style:  \"{style}\"  Text height:  {height:.4}  Justify:  Left"));
        Ok(Step::Continue)
    }
    fn prompt(&self, s: &Session) -> Prompt {
        if self.asks_justify {
            return Prompt::new("Enter an option", Accept::TEXT).kw(&JUSTIFY);
        }
        match self.step {
            At::Start => Prompt::new("Specify start point of text", Accept::POINT).kw(&["Justify"]),
            At::Height(at) => {
                let height = last_height(s).unwrap_or(0.2);
                Prompt::new("Specify height", Accept::POINT_OR_NUMBER).default(format!("{height:.4}")).base(at)
            }
            At::Rotation(at, _) => Prompt::new("Specify rotation angle of text", Accept::POINT_OR_NUMBER).default("0").base(at),
            At::Words { .. } if self.lines > 0 && self.note.is_some() => Prompt::new("Enter the next line", Accept::TEXT),
            At::Words { .. } => Prompt::new("Enter text", Accept::TEXT),
        }
    }
    fn input(&mut self, s: &mut Session, i: Input) -> Result<Step> {
        if self.asks_justify {
            if let Input::Keyword(word) | Input::Text(word) = i {
                self.justify = justify(&word).unwrap_or(self.justify);
                self.asks_justify = false;
            }
            return Ok(Step::Continue);
        }
        self.step = match (self.step, i) {
            (At::Start, Input::Keyword(_)) => {
                self.asks_justify = true;
                At::Start
            }
            (At::Start, Input::Point(at)) => At::Height(at),
            (At::Height(at), Input::Enter) => At::Rotation(at, last_height(s)?),
            (At::Height(at), Input::Point(p)) => At::Rotation(at, at.dist(p).max(1e-9)),
            (At::Height(at), Input::Text(t)) => {
                let height = parse_distance(&t).filter(|h| *h > 0.0).ok_or_else(|| say("Requires a positive height."))?;
                s.doc_mut()?.header.set_f64("TEXTSIZE", height);
                At::Rotation(at, height)
            }
            (At::Rotation(at, height), Input::Enter) => At::Words { at, height, rotation: 0.0 },
            (At::Rotation(at, height), Input::Point(p)) => At::Words { at, height, rotation: at.angle_to(p) },
            (At::Rotation(at, height), Input::Text(t)) => {
                At::Words { at, height, rotation: parse_angle(&t).ok_or_else(|| say("Requires an angle."))? }
            }
            (At::Words { .. }, Input::Text(t)) if let Some(Some(note)) = self.note => {
                let words = format!("{}\n{t}", says(s, note)?);
                reword(s, note, &words)?;
                self.lines += 1;
                self.step
            }
            (At::Words { at, height, rotation }, Input::Text(t)) => {
                let down = Vec2::from_angle(rotation - PI / 2.0) * (height * 5.0 / 3.0 * self.lines as f64);
                let line = text(s, at + down, &t, height, rotation, self.justify)?;
                let made = s.add_entity(line)?;
                self.note = self.note.map(|_| Some(made));
                self.lines += 1;
                self.step
            }
            (At::Words { .. }, Input::Enter) => return Ok(Step::Done),
            (step, _) => step,
        };
        Ok(Step::Continue)
    }
}

const NOT_A_TEXT: &str = "Select a text.";

fn says(s: &Session, h: Handle) -> Result<String> {
    match s.doc()?.entity(h).map(|e| &e.kind) {
        Some(EntityKind::Text(t)) => Ok(t.value.clone()),
        _ => Err(say(NOT_A_TEXT)),
    }
}

fn check_free(s: &Session, h: Handle) -> Result<()> {
    if is_locked(s.doc()?, h) { Err(say("The object is on a locked layer.")) } else { Ok(()) }
}

/// Makes the text say `words`, and gives what it said.
fn reword(s: &mut Session, h: Handle, words: &str) -> Result<String> {
    check_free(s, h)?;
    let before = says(s, h)?;
    s.doc_mut()?.modify_entity(h, |e| {
        if let EntityKind::Text(t) = &mut e.kind {
            t.value = words.into();
        }
    })?;
    Ok(before)
}

fn run_edit(s: &mut Session, p: &Value) -> Result<Value> {
    let h = targets(s, p)?.first().copied().ok_or_else(|| bad("textedit", "`handle` is required"))?;
    let words = str_param(p, "text").ok_or_else(|| bad("textedit", "`text` is required"))?;
    if words.len() > 1_000_000 {
        return Err(bad("textedit", "text is too long"));
    }
    reword(s, h, words)?;
    Ok(json!({ "handle": h.hex() }))
}

#[derive(Default)]
struct TextEditM {
    /// The text that gets new words, and what it says.
    text: Option<(Handle, String)>,
    /// The texts changed so far and what each said, for the Undo option.
    before: Vec<(Handle, String)>,
    /// Ends after one text.
    single: bool,
    asks_mode: bool,
}

impl TextEditM {
    fn next(&mut self) -> Result<Step> {
        self.text = None;
        Ok(if self.single { Step::Done } else { Step::Continue })
    }
}

impl Interactive for TextEditM {
    fn name(&self) -> &'static str {
        "TEXTEDIT"
    }
    fn editing(&self) -> Option<Handle> {
        self.text.as_ref().map(|(h, _)| *h)
    }
    fn prompt(&self, _s: &Session) -> Prompt {
        match &self.text {
            _ if self.asks_mode => {
                let now = if self.single { "Single" } else { "Multiple" };
                Prompt::new("Enter a text edit mode option", Accept::KEYWORD).kw(&["Single", "Multiple"]).default(now)
            }
            None => Prompt::new("Select an annotation object", Accept::POINT).kw(&["Undo", "Mode"]),
            Some((_, says)) => Prompt::new("Enter new text", Accept::TEXT).default(says.chars().take(40).collect::<String>()),
        }
    }
    fn input(&mut self, s: &mut Session, i: Input) -> Result<Step> {
        if self.asks_mode {
            match i {
                Input::Keyword(k) => self.single = k == "Single",
                Input::Enter => {}
                _ => return Err(say("Enter Single or Multiple.")),
            }
            self.asks_mode = false;
            return Ok(Step::Continue);
        }
        match (&self.text, i) {
            (None, Input::Point(p)) => {
                let h = s.pick_object(p, s.reach())?.ok_or_else(|| say("*Invalid selection*"))?;
                check_free(s, h)?;
                self.text = Some((h, says(s, h)?));
            }
            (Some((h, _)), Input::Text(words) | Input::Keyword(words)) => {
                let h = *h;
                self.before.push((h, reword(s, h, &words)?));
                return self.next();
            }
            (Some(_), Input::Enter) => return self.next(),
            (None, Input::Enter) => return Ok(Step::Done),
            (None, Input::Keyword(k)) if k == "Mode" => self.asks_mode = true,
            (None, Input::Keyword(_)) => match self.before.pop() {
                Some((h, words)) => {
                    reword(s, h, &words)?;
                }
                None => s.echo("Everything has been undone"),
            },
            _ => {}
        }
        Ok(Step::Continue)
    }
}
