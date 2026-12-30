// Adapted from CADCraft, Copyright (c) 2026 ArtCraft Team and the CADCraft contributors, MIT OR Apache-2.0.
//! What a command asks for, what it is given, and the interface of a command that asks.

use serde::Serialize;

use super::{Result, Session};
use crate::own::doc::{Entity, EntityKind, Handle};
use crate::own::geom::{Mat3, Vec2};
use crate::own::snap::Deferred;

/// The word that tells a command moving shapes that they are held with the button down: the next point is where they are held,
/// the one after it where the button comes up.
pub const HELD: &str = "held";

/// What a prompt accepts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Accept {
    pub point: bool,
    pub number: bool,
    pub text: bool,
    pub select: bool,
    /// Enter means something: it ends the command or takes the default.
    pub enter: bool,
}

impl Accept {
    /// Only one of the options.
    pub const KEYWORD: Accept = Accept { point: false, number: false, text: false, select: false, enter: true };
    pub const POINT: Accept = Accept { point: true, ..Accept::KEYWORD };
    pub const POINT_OR_NUMBER: Accept = Accept { number: true, ..Accept::POINT };
    pub const NUMBER: Accept = Accept { number: true, ..Accept::KEYWORD };
    pub const TEXT: Accept = Accept { text: true, ..Accept::KEYWORD };
    pub const SELECT: Accept = Accept { select: true, ..Accept::POINT };

    /// Only words: what is typed is taken as it stands, spaces included.
    pub(super) fn only_text(self) -> bool {
        self.text && !self.point && !self.number
    }
}

/// What a command says beside the pointer of a click there: "-> 3 wires".
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Says {
    pub text: String,
    /// The click would do nothing, and `text` says why.
    pub refused: bool,
}

/// What a number asked for is a measure of. The command has it in the drawing's unit; the person sees and types it in the
/// unit the drawing is read in ([`ReadIn`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Sized {
    Length,
    Area,
}

/// What a measuring command reads off the drawing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Measured {
    /// From one point to another, with how far that is across and up the sheet.
    Distance { length: f64, horizontal: f64, vertical: f64 },
    /// Along more than two points.
    Path { length: f64 },
    /// An area and the length round it.
    Area { area: f64, perimeter: f64 },
    /// Several areas together, those taken off less.
    TotalArea { area: f64 },
}

/// The unit a drawing's lengths are read in, and how long the thing drawn is for each unit of the drawing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ReadIn {
    pub unit: &'static str,
    pub scale: f64,
}

/// How X and Y are typed and shown: counted from `zero`, a point of the drawing, with `scale` of the unit typed to each of the
/// drawing's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TypedFrom {
    pub zero: Vec2,
    pub scale: f64,
}

impl TypedFrom {
    pub(crate) fn to_typed(self, p: Vec2) -> Vec2 {
        (p - self.zero) * self.scale
    }
    pub(crate) fn to_drawing(self, typed: Vec2) -> Vec2 {
        self.zero + typed / self.scale
    }
}

impl Default for ReadIn {
    fn default() -> Self {
        ReadIn { unit: "mm", scale: 1.0 }
    }
}

impl ReadIn {
    /// How many of the unit read are in one of the drawing's.
    pub(super) fn each(self, sized: Sized) -> f64 {
        match sized {
            Sized::Length => self.scale,
            Sized::Area => self.scale * self.scale,
        }
    }
}

impl Measured {
    /// The same of the thing drawn, in `r`'s unit.
    #[must_use]
    pub fn read_in(self, r: ReadIn) -> Measured {
        let n = r.scale;
        match self {
            Measured::Distance { length, horizontal, vertical } => {
                Measured::Distance { length: length * n, horizontal: horizontal * n, vertical: vertical * n }
            }
            Measured::Path { length } => Measured::Path { length: length * n },
            Measured::Area { area, perimeter } => Measured::Area { area: area * n * n, perimeter: perimeter * n },
            Measured::TotalArea { area } => Measured::TotalArea { area: area * n * n },
        }
    }
}

/// The canvas's own options that are written as a short form, and what each is called. The capitals are what is typed.
const SHORT_FORMS: &[(&str, &str)] = &[
    ("eXit", "Exit"),
    ("mOde", "Mode"),
    ("eRase", "Erase"),
    ("cuTting edges", "Cutting edges"),
    ("cLose", "Close"),
    ("CLose", "Close"),
    ("CEnter", "Centre"),
    ("mEthod", "Method"),
    ("DElta", "Delta"),
    ("DYnamic", "Dynamic"),
    ("3P", "Three points"),
    ("2P", "Two points"),
    ("Ttr (tan tan radius)", "Two tangents and radius"),
    ("Center", "Centre"),
    ("TL", "Top left"),
    ("TC", "Top centre"),
    ("TR", "Top right"),
    ("ML", "Middle left"),
    ("MC", "Middle centre"),
    ("MR", "Middle right"),
    ("BL", "Bottom left"),
    ("BC", "Bottom centre"),
    ("BR", "Bottom right"),
];

/// A question of the running command.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Prompt {
    pub message: String,
    /// The options, their short forms in capitals ("Undo", "eXit").
    pub keywords: Vec<String>,
    /// What an option is called where it is shown to a person, for those that are a short form (`R`: "Rotate").
    #[serde(skip)]
    pub names: Vec<(String, String)>,
    /// Answers to pick from beside the options, each the whole text it answers with (a name, a place): never short for one.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub choices: Vec<String>,
    pub default: Option<String>,
    pub accept: Accept,
    /// Where the rubber band starts: a typed distance, ortho and polar go from here.
    pub base: Option<Vec2>,
    /// What is typed is measured from the base in a unit of its own, this long on the page (a millimetre of what a scaled
    /// view shows). Then a typed point is always how far to go from the base, with `@` or without.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unit: Option<f64>,
    /// The command can work with a [`Deferred`] snap here; elsewhere one arrives as the point it was picked at.
    pub deferred: bool,
    /// The base is a rectangle's first corner, so ortho leaves the opposite one alone.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub corner: bool,
    /// The point is where a thing stands that lines are drawn to: with snap on it is always on the grid, whatever is drawn or was
    /// pointed at beside it.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub on_grid: bool,
    /// The point follows what the person holds with the button down, wherever on it that is: object snaps, polar and tracking do
    /// not pull it. The grid still does while snap is on.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub held: bool,
    /// Shapes hang on the pointer with the button down: beside it stand only how far and at what angle, clear of the shapes.
    #[serde(skip)]
    pub dragged: bool,
    /// A distance from the base is asked for (a radius); a point answers with how far it is.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub distance: bool,
    /// An angle round the base is asked for.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub angle: bool,
    /// The number asked for is a length or an area of what is drawn; `None` for a count, a factor or an angle, and for a size on
    /// the paper such as a text's height.
    #[serde(skip)]
    pub sized: Option<Sized>,
    /// The grip that is stretched to the point, by its shape and number: the window offers its lengths as fields.
    #[serde(skip)]
    pub grip: Option<(Handle, usize)>,
}

impl Prompt {
    pub fn new(message: impl Into<String>, accept: Accept) -> Self {
        Prompt { message: message.into(), accept, ..Default::default() }
    }
    pub fn kw(mut self, keywords: &[&str]) -> Self {
        self.keywords = keywords.iter().map(ToString::to_string).collect();
        self
    }
    /// What the options that are short forms are called (`names`).
    #[must_use]
    pub fn named(mut self, names: &[(&str, &str)]) -> Self {
        self.names = names.iter().map(|(option, name)| (option.to_string(), name.to_string())).collect();
        self
    }
    /// What `option` is called where it is shown to a person; the option itself where it has no other name.
    pub fn name_of<'a>(&'a self, option: &'a str) -> &'a str {
        let own = self.names.iter().map(|(o, name)| (o.as_str(), name.as_str()));
        own.chain(SHORT_FORMS.iter().copied()).find(|(o, _)| *o == option).map_or(option, |(_, name)| name)
    }
    /// Answers to pick from (`choices`).
    pub fn offer(mut self, choices: Vec<String>) -> Self {
        self.choices = choices;
        self
    }
    pub fn base(mut self, p: Vec2) -> Self {
        self.base = Some(p);
        self
    }
    pub fn base_opt(mut self, p: Option<Vec2>) -> Self {
        self.base = p;
        self
    }
    /// Typed values count from `p`, in units this long on the page (`unit`).
    pub fn measured(mut self, p: Vec2, unit: f64) -> Self {
        self.unit = Some(unit).filter(|u| u.is_finite() && *u > 0.0);
        self.base(p)
    }
    /// `p` is a rectangle's first corner (`corner`).
    pub fn corner(mut self, p: Vec2) -> Self {
        self.corner = true;
        self.base(p)
    }
    /// The point goes with what is held (`held`).
    #[must_use]
    pub fn held(mut self, held: bool) -> Self {
        self.held = held;
        self
    }
    /// Shapes hang on the pointer with the button down (`dragged`).
    #[must_use]
    pub fn dragged(mut self, dragged: bool) -> Self {
        self.dragged = dragged;
        self
    }
    /// Keeps the point on the grid (`on_grid`).
    #[must_use]
    pub fn on_grid(mut self) -> Self {
        self.on_grid = true;
        self
    }
    /// Asks for a distance from the base (`distance`).
    pub fn distance(mut self) -> Self {
        self.distance = true;
        self.length()
    }
    /// The number asked for is a length (`sized`).
    pub fn length(mut self) -> Self {
        self.sized = Some(Sized::Length);
        self
    }
    /// The number asked for is an area (`sized`).
    pub fn area(mut self) -> Self {
        self.sized = Some(Sized::Area);
        self
    }
    /// Asks for an angle round the base (`angle`).
    pub fn angle(mut self) -> Self {
        self.angle = true;
        self
    }
    /// Takes deferred snaps (`deferred`).
    pub fn deferred(mut self) -> Self {
        self.deferred = true;
        self
    }
    pub fn default(mut self, d: impl Into<String>) -> Self {
        self.default = Some(d.into());
        self
    }

    /// Whether a click here picks shapes: at "Select objects", and where a point picks one ("Select first line"). The
    /// window shows the pick box there.
    pub fn picks_objects(&self) -> bool {
        self.accept.select || (self.accept.point && self.message.starts_with("Select"))
    }

    /// Whether a place on the page is asked for, not a shape: then the cursor snaps.
    pub fn asks_place(&self) -> bool {
        self.accept.point && !self.picks_objects()
    }

    /// As the command line shows it: "Specify next point or [Undo/Close] <default>:".
    pub fn display(&self) -> String {
        let mut out = self.message.clone();
        let options: Vec<&str> = self.choices.iter().chain(&self.keywords).map(String::as_str).collect();
        if !options.is_empty() {
            out.push_str(self.keyword_lead());
            out.push_str(&options.join("/"));
            out.push(']');
        }
        if let Some(d) = &self.default {
            out.push_str(&format!(" <{d}>"));
        }
        out.push(':');
        out
    }

    /// What stands between the message and the options. After a question, or a request for an option, they are the
    /// answers: " [". Otherwise they are other things to do than what is asked: " or [".
    pub fn keyword_lead(&self) -> &'static str {
        if self.message.is_empty() {
            "["
        } else if self.message.ends_with('?') || ["Enter an option", "Enter property to change"].iter().any(|m| self.message.starts_with(m)) {
            " ["
        } else {
            " or ["
        }
    }

    /// The option `text` stands for, in any case: the whole word, its capitals, or a start of it that goes past the last
    /// capital (`LTS` is ltScale, while `L` alone could be several).
    pub fn match_keyword(&self, text: &str) -> Option<String> {
        let typed = text.trim().to_ascii_lowercase();
        if typed.is_empty() {
            return None;
        }
        let capital = |c: char| c.is_ascii_uppercase() || c.is_ascii_digit();
        let short = |k: &str| {
            let caps: String = k.chars().filter(|c| capital(*c)).collect();
            if caps.is_empty() { k.chars().take(1).collect() } else { caps }
        };
        let whole = |k: &&String| k.eq_ignore_ascii_case(&typed) || short(k).eq_ignore_ascii_case(&typed);
        let start = |k: &&String| {
            let past = k.char_indices().rfind(|(_, c)| capital(*c)).map_or(1, |(i, _)| i + 1);
            typed.len() >= past && k.to_ascii_lowercase().starts_with(&typed)
        };
        self.keywords.iter().find(whole).or_else(|| self.keywords.iter().find(start)).cloned()
    }
}

/// An answer to the running command.
#[derive(Clone, Debug, PartialEq)]
pub enum Input {
    Point(Vec2),
    /// A deferred snap; only a prompt that takes one gets it (`Prompt::deferred`).
    Deferred(Deferred),
    Keyword(String),
    /// Free text, or a number, a distance or an angle the command reads.
    Text(String),
    /// Shapes, at a prompt that selects.
    Pick(Vec<Handle>),
    Enter,
    Cancel,
}

/// What a command does after an answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Continue,
    Done,
    Cancel,
}

/// A command that asks for what it needs, one prompt after the other.
pub trait Interactive: Send {
    fn name(&self) -> &'static str;
    fn prompt(&self, s: &Session) -> Prompt;
    /// An error is shown and the same prompt asked again.
    fn input(&mut self, s: &mut Session, i: Input) -> Result<Step>;
    /// Called once at the start; the command may end here (ERASE with shapes already selected).
    fn begin(&mut self, _s: &mut Session) -> Result<Step> {
        Ok(Step::Continue)
    }
    /// Whether Esc takes back a step now ([`Interactive::back`]); otherwise it ends the command.
    fn takes_back(&self, _s: &Session) -> bool {
        false
    }
    /// Esc: takes back the last step, as its Undo does. Called only while [`Interactive::takes_back`] says there is one.
    fn back(&mut self, _s: &mut Session) {}
    /// Called when the command is given up (Esc, or another command starts).
    fn cancelled(&mut self, _s: &mut Session) {}
    /// The rubber band for the cursor's place, drawn as a new shape would be.
    fn preview(&self, _s: &Session, _cursor: Vec2) -> Vec<EntityKind> {
        Vec::new()
    }
    /// Shapes shown with a look of their own, under the rubber band.
    fn preview_objects(&self, _s: &Session, _cursor: Vec2) -> Vec<Entity> {
        Vec::new()
    }
    /// What a click at the cursor would do, in words the window shows beside the pointer.
    fn says(&self, _s: &Session, _cursor: Vec2) -> Option<Says> {
        None
    }
    /// What a measuring command reads with the cursor there, in the drawing's own unit.
    fn measured(&self, _s: &Session, _cursor: Vec2) -> Option<Measured> {
        None
    }
    /// The points a measuring command shows its line through with the cursor there: from two of them the line has its level
    /// and its upright part beside it, each with its length on it.
    fn measured_line(&self, _s: &Session, _cursor: Vec2) -> Vec<Vec2> {
        Vec::new()
    }
    /// The value the cursor would give, as the prompt asks for it.
    fn live_value(&self, _s: &Session, _cursor: Vec2) -> Option<String> {
        None
    }
    /// What the command calls itself while it works on what it has now, where its own name says less.
    fn title(&self) -> Option<&'static str> {
        None
    }
    /// The shapes shown somewhere else for the cursor: where they are now is faded.
    fn leaves(&self, _s: &Session) -> Vec<Handle> {
        Vec::new()
    }
    /// The part of the shape `h` under the cursor that a click would change (TRIM: the piece that goes). `None`: all of it.
    fn highlight(&self, _s: &Session, _h: Handle, _cursor: Vec2) -> Option<Vec<EntityKind>> {
        None
    }
    /// The same for every shape the next click would change (TRIM: what a fence takes off). `None`: the click changes one.
    fn highlight_all(&self, _s: &Session, _cursor: Vec2) -> Option<Vec<(Handle, EntityKind)>> {
        None
    }
    /// The text whose words are asked for, as it is now: the window asks for them where it stands.
    fn writing(&self, _s: &Session) -> Option<EntityKind> {
        None
    }
    /// The preview as shapes of the drawing under one transform, when it is that (MOVE, ROTATE): drawing them that way
    /// costs less than making them again for every place of the cursor.
    fn drag(&self, _s: &Session, _cursor: Vec2) -> Option<Drag> {
        None
    }
}

/// Shapes that follow the cursor ([`Interactive::drag`]).
#[derive(Clone, Debug)]
pub struct Drag {
    pub handles: Vec<Handle>,
    pub matrix: Mat3,
    /// Drawn as well, already where it belongs: the rubber band, and shapes the transform can't show.
    pub extra: Vec<EntityKind>,
    /// The shapes are the clipboard's, not the drawing's.
    pub clipboard: bool,
    /// What is joined to the shapes is drawn again to fit, not only taken along at its end.
    pub joined: bool,
    /// The shapes stay where they are too: the click makes copies.
    pub copies: bool,
}
