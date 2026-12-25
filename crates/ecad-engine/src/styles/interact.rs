//! The text tools: Show/Hide Text and Move Text (`textplace`). Like every ECAD form it only collects
//! and resolves values; each click commits the command's JSON form (`showtext`).

use crate::ProjectError;
use ecad_canvas::doc::Handle;
use ecad_canvas::{Accept, Input, Interactive, Prompt, Session, Step};
use ecad_model::Word;
use ecad_model::{DeviceId, Form, PageId, RepresentationId, Subject};

use crate::pointer::pick::{can_start, in_range, pick, read};
use crate::project::Mapped;
use crate::properties::forms::{R, Safe, not_a_point, other, safely};
use crate::styles::commands::{ShowLevelWord, Showtext, ShowtextParams};
use ecad_electrical::commands::input::OUT_OF_RANGE;
use ecad_electrical::devices::texts::TextOf;
use ecad_electrical::styles::commands::text::ShownAt;
use ecad_electrical::styles::commands::text_places::{PlacedText, Textplace, TextplaceParams};
use ecad_electrical::wires::labels::Which;
use ecad_model::look::TextKind;

const PICK_A_TEXT: &str = "Pick a tag, a label or a symbol.";
const FREE_TEXT: &str = "That is free text; erase it to remove it.";
const NOTHING_HIDDEN: &str = "Nothing is hidden on this symbol.";
const LEVELS: [&str; 4] = ["Device", "Page", "Project", "Symbol"];

/// The level the next click writes (default Symbol).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Level {
    #[default]
    Symbol,
    Device,
    Page,
    Project,
}

/// `showtext`: pick derived texts to hide (or hidden ones to show), at a chosen level.
pub(crate) fn showtext(s: &Session) -> R<Box<dyn Interactive>> {
    can_start(s)?;
    Ok(Box::new(Safe(ShowText::default())))
}

#[derive(Default)]
struct ShowText {
    level: Level,
}

/// What a click named: a derived text (its symbol or box, what it is, whether it is shown) or a
/// symbol.
enum Picked {
    Text { rep: RepresentationId, of: TextOf, component: Option<DeviceId>, symbol: bool, shown: bool, page: PageId },
    Symbol { rep: RepresentationId, component: DeviceId, page: PageId, tag_hidden: bool },
}

impl ShowText {
    fn picked(s: &Session, h: Handle) -> Result<Picked, ProjectError> {
        read(s, |p, page| {
            let doc = p.ledger.document();
            let map = &p.pages.get(&page).ok_or(ProjectError::refused(PICK_A_TEXT))?.map;
            let texts = || crate::devices::draw::all_texts_on_page(doc, page);
            if let Some((rep, of)) = map.tag_text_of(h) {
                let r = doc.representations().get(&rep).ok_or(ProjectError::refused(PICK_A_TEXT))?;
                let component = match r.subject {
                    Subject::Device(c) => Some(c),
                    _ => None,
                };
                let shown = texts().iter().find(|t| t.text.rep == rep && t.text.of == of).is_none_or(|t| t.shown);
                return Ok(Picked::Text { rep, of, component, symbol: r.form == Form::Symbol, shown, page });
            }
            match map.get(h) {
                Some(Mapped::Item(i)) => match doc.representation_of_item(i) {
                    Some((rep, r)) => match r.subject {
                        Subject::Device(c) if r.form == Form::Symbol => {
                            let tag_hidden = texts().iter().any(|t| t.text.rep == rep && t.text.of == TextOf::Tag && !t.shown);
                            Ok(Picked::Symbol { rep, component: c, page, tag_hidden })
                        }
                        _ => Err(ProjectError::refused(PICK_A_TEXT)),
                    },
                    None => {
                        let free = doc
                            .items()
                            .get(&i)
                            .is_some_and(|x| matches!(x.kind, ecad_model::ItemKind::Primitive(ecad_model::Primitive::Text { .. })));
                        Err(ProjectError::refused(if free { FREE_TEXT } else { PICK_A_TEXT }))
                    }
                },
                _ => Err(ProjectError::refused(PICK_A_TEXT)),
            }
        })
    }

    fn change(&self, s: &mut Session, picked: Picked) -> R<Step> {
        let (rep, component, page, kind, show) = match picked {
            Picked::Text { rep, of, component, symbol, shown, page } => {
                (rep, component, page, ecad_electrical::devices::hover::derived_text_kind(of, symbol), ecad_model::naming::words::flag_word(!shown))
            }
            Picked::Symbol { tag_hidden: false, .. } => return Err(other(NOTHING_HIDDEN)),
            Picked::Symbol { rep, component, page, .. } => (rep, Some(component), page, TextKind::Tag, ecad_model::naming::words::flag_word(true)),
        };
        let mut params = ShowtextParams::new(kind, <ecad_model::look::Shown as Word>::parse(show));
        match (self.level, component) {
            (Level::Symbol, Some(_)) => params.representation = Some(rep),
            (Level::Device, Some(c)) => params.device = Some(c),
            (Level::Page, _) | (Level::Symbol | Level::Device, None) => params.page = Some(page),
            (Level::Project, _) => {}
        }
        let v = crate::commands::call::<Showtext>(s, params).map_err(|e| other(e.to_string()))?;
        let at = match v.level {
            ShowLevelWord::Symbol => ShownAt::Symbol,
            ShowLevelWord::Device => ShownAt::Device,
            ShowLevelWord::Page => ShownAt::Page(v.target.as_deref().and_then(PageId::parse)),
            ShowLevelWord::Wire | ShowLevelWord::Cable | ShowLevelWord::Project => ShownAt::Elsewhere,
        };
        let words =
            read(s, |p, _| Ok(ecad_electrical::styles::commands::text::showtext_echo(p.ledger.document(), at, v.changed, kind, show, component)))
                .unwrap_or_default();
        s.echo(words);
        Ok(Step::Continue)
    }

    fn step(&mut self, s: &mut Session, i: Input) -> R<Step> {
        match i {
            Input::Point(p) if !in_range(p) => Err(other(OUT_OF_RANGE)),
            Input::Point(p) => {
                let h = pick(s, p).ok_or_else(|| other(PICK_A_TEXT))?;
                let picked = Self::picked(s, h).map_err(other)?;
                self.change(s, picked)
            }
            Input::Keyword(k) | Input::Text(k) => {
                let w = k.trim().to_ascii_lowercase();
                self.level = match LEVELS.iter().find(|x| !w.is_empty() && x.to_ascii_lowercase().starts_with(&w)).copied() {
                    Some("Device") => Level::Device,
                    Some("Page") => Level::Page,
                    Some("Project") => Level::Project,
                    Some(_) => Level::Symbol,
                    None => return Err(not_a_point(&k)),
                };
                Ok(Step::Continue)
            }
            Input::Enter => Ok(Step::Done),
            _ => Ok(Step::Continue),
        }
    }
}

impl Interactive for ShowText {
    fn name(&self) -> &'static str {
        "SHOWTEXT"
    }
    fn prompt(&self, _s: &Session) -> Prompt {
        let default = match self.level {
            Level::Symbol => "Symbol",
            Level::Device => "Device",
            Level::Page => "Page",
            Level::Project => "Project",
        };
        let others: Vec<&str> = LEVELS.iter().copied().filter(|l| *l != default).collect();
        Prompt::new(format!("Pick a text to hide, or a symbol to show its hidden texts <{default}>"), Accept::POINT).kw(&others)
    }
    fn input(&mut self, s: &mut Session, i: Input) -> R<Step> {
        safely(s, "showtext", |s| self.step(s, i))
    }
}

// ---------------------------------------------------------------- Move Text

const PICK_TO_MOVE: &str = "Pick a tag or label to move.";
const CLICK_A_WIRE: &str = "Click a wire.";
const FREE_TEXT_MOVE: &str = "That is free text; use MOVE.";
const SHOW_FIRST: &str = "Show it first (Show/Hide Text, or Show Hidden Text).";

/// `textplace`: pick a tag or label, then click where it goes (or Reset it).
pub(crate) fn textplace(s: &Session) -> R<Box<dyn Interactive>> {
    can_start(s)?;
    Ok(Box::new(Safe(TextPlace::default())))
}

#[derive(Default)]
struct TextPlace {
    /// Reset (keyword before the pick): the next pick removes the stored place.
    reset: bool,
    picked: Option<(RepresentationId, TextOf, String)>,
    /// Another (keyword before the pick): each wire clicked shows its number there too.
    another: bool,
    /// A wire label picked: its line, and which of the line's labels it is.
    wire_label: Option<(RepresentationId, Which)>,
    /// A cable's length picked.
    length: Option<ecad_model::CableId>,
    /// A justification typed after **Justify**.
    justify: Option<ecad_model::Justify>,
    asking_justify: bool,
}

impl TextPlace {
    fn pick_text(s: &Session, h: Handle) -> Result<(RepresentationId, TextOf, String), ProjectError> {
        read(s, |p, page| {
            let doc = p.ledger.document();
            let map = &p.pages.get(&page).ok_or(ProjectError::refused(PICK_TO_MOVE))?.map;
            if let Some((rep, of)) = map.reference_text_of(doc, h) {
                return Ok((rep, of, "Reference".to_string()));
            }
            match map.tag_text_of(h) {
                Some((rep, of)) => {
                    let r = doc.representations().get(&rep).ok_or(ProjectError::refused(PICK_TO_MOVE))?;
                    if r.form != Form::Symbol {
                        return Err(ProjectError::refused(PICK_TO_MOVE));
                    }
                    // A motor's rating line has no place of its own: it moves with its tag.
                    let of = if of == TextOf::Rating && !ecad_electrical::devices::texts::shows_own_rating(doc, r) { TextOf::Tag } else { of };
                    let t = crate::devices::draw::all_texts_on_page(doc, page).into_iter().find(|t| t.text.rep == rep && t.text.of == of);
                    if t.as_ref().is_some_and(|t| !t.shown) {
                        return Err(ProjectError::refused(SHOW_FIRST));
                    }
                    let what = match of {
                        TextOf::ConnectionPoint(_) => "Label".to_string(),
                        TextOf::Rating => "Rating".to_string(),
                        _ => match r.subject {
                            Subject::Device(c) => format!("Tag {}", ecad_electrical::devices::tags::tag_words(doc, c)),
                            _ => "Tag".to_string(),
                        },
                    };
                    Ok((rep, of, what))
                }
                None => match map.get(h) {
                    Some(Mapped::Item(i)) if doc.representation_of_item(i).is_none() => Err(ProjectError::refused(FREE_TEXT_MOVE)),
                    _ => Err(ProjectError::refused(PICK_TO_MOVE)),
                },
            }
        })
    }

    /// The wire label drawn as `h`.
    fn wire_label_of(s: &Session, h: Handle) -> Option<(RepresentationId, Which)> {
        read(s, |p, page| {
            let named = p.pages.get(&page).and_then(|v| v.map.label_rep(h));
            Ok(named.and_then(|(rep, number)| {
                let labels = crate::wires::draw::labels_on_page(p.ledger.document(), page);
                labels.into_iter().find(|l| l.rep == rep && l.which.number() == number).map(|l| (rep, l.which))
            }))
        })
        .ok()
        .flatten()
    }

    /// The wire drawn as `h` shows its number at `at` too; the next click may be another.
    fn number_there_too(s: &mut Session, h: Handle, at: ecad_model::Pt) -> R<Step> {
        let line = read(s, |p, page| {
            let item = p.pages.get(&page).and_then(|v| v.map.get(h));
            let Some(Mapped::Item(i)) = item else { return Ok(None) };
            Ok(p.ledger.document().representation_of_item(i).filter(|(_, r)| matches!(r.subject, Subject::Route(_))).map(|(rep, _)| rep))
        });
        let rep = line.map_err(other)?.ok_or_else(|| other(CLICK_A_WIRE))?;
        let params = TextplaceParams {
            kind: Some(PlacedText::WireLabel),
            at: Some(ecad_electrical::commands::input::Point(at)),
            another: Some(true),
            ..TextplaceParams::of(rep, TextOf::Tag)
        };
        crate::commands::call::<Textplace>(s, params).map_err(|e| other(e.to_string()))?;
        s.echo("The number is shown there too.");
        Ok(Step::Continue)
    }

    /// Wire label `which` of line `rep` goes to the place on its wire nearest `at`, or back to the program (none).
    fn place_wire_label(s: &mut Session, rep: RepresentationId, which: Which, at: Option<ecad_model::Pt>) -> R<Step> {
        let (leg, place) = match which {
            Which::Only => (None, None),
            Which::Leg(l) => (Some(l), None),
            Which::Place(n) => (None, Some(n)),
            Which::End(_) => return Err(other(ecad_electrical::styles::commands::text_places::END_STAYS)),
        };
        let params = TextplaceParams {
            kind: Some(PlacedText::WireLabel),
            leg,
            place,
            at: at.map(ecad_electrical::commands::input::Point),
            reset: at.is_none().then_some(true),
            ..TextplaceParams::of(rep, TextOf::Tag)
        };
        crate::commands::call::<Textplace>(s, params).map_err(|e| other(e.to_string()))?;
        s.echo(match (at, which) {
            (Some(_), _) => "Wire label moved along its wire. Reset puts it back.",
            (None, Which::Place(_)) => "The number is no longer shown there.",
            (None, _) => "The wire label is placed automatically again.",
        });
        Ok(Step::Done)
    }

    /// The length of `cable` goes beside the place on its cores nearest `at`, or back to the program (none).
    fn place_length(s: &mut Session, cable: ecad_model::CableId, at: Option<ecad_model::Pt>) -> R<Step> {
        let params = TextplaceParams {
            representation: None,
            kind: Some(PlacedText::CableLength),
            connection_point: None,
            cable: Some(cable),
            at: at.map(ecad_electrical::commands::input::Point),
            reset: at.is_none().then_some(true),
            ..TextplaceParams::of(RepresentationId(0), TextOf::Tag)
        };
        crate::commands::call::<Textplace>(s, params).map_err(|e| other(e.to_string()))?;
        s.echo(match at {
            Some(_) => "Cable length moved along its cores. Reset puts it back.",
            None => "The cable length is placed automatically again.",
        });
        Ok(Step::Done)
    }

    fn step(&mut self, s: &mut Session, i: Input) -> R<Step> {
        match (i, self.picked.clone()) {
            (Input::Point(p), _) if !in_range(p) => Err(other(OUT_OF_RANGE)),
            (Input::Point(p), None) => {
                let at = ecad_model::Pt::new(p.x, p.y);
                if let Some((rep, which)) = self.wire_label {
                    return Self::place_wire_label(s, rep, which, Some(at));
                }
                if let Some(cable) = self.length {
                    return Self::place_length(s, cable, Some(at));
                }
                let h = pick(s, p).ok_or_else(|| other(if self.another { CLICK_A_WIRE } else { PICK_TO_MOVE }))?;
                if self.another {
                    return Self::number_there_too(s, h, at);
                }
                if let Some((rep, which)) = Self::wire_label_of(s, h) {
                    if self.reset {
                        return Self::place_wire_label(s, rep, which, None);
                    }
                    self.wire_label = Some((rep, which));
                    return Ok(Step::Continue);
                }
                let length = read(s, |p, page| Ok(p.pages.get(&page).and_then(|v| v.map.length_of(h)))).map_err(other)?;
                if let Some(cable) = length {
                    if self.reset {
                        return Self::place_length(s, cable, None);
                    }
                    self.length = Some(cable);
                    return Ok(Step::Continue);
                }
                let (rep, of, what) = Self::pick_text(s, h).map_err(other)?;
                if self.reset {
                    let q = TextplaceParams { reset: Some(true), ..TextplaceParams::of(rep, of) };
                    crate::commands::call::<Textplace>(s, q).map_err(|e| other(e.to_string()))?;
                    s.echo(format!("{what} is placed automatically again."));
                    return Ok(Step::Done);
                }
                self.picked = Some((rep, of, what));
                Ok(Step::Continue)
            }
            (Input::Point(p), Some((rep, of, what))) => {
                // Near one of its symbol's eight anchors it snaps there; Shift (or a typed justification) places it freely.
                let snap = if s.shift_down || self.justify.is_some() {
                    None
                } else {
                    read(s, |pr, page| {
                        let doc = pr.ledger.document();
                        let Some(now) = crate::devices::draw::all_texts_on_page(doc, page).into_iter().find(|t| t.text.rep == rep && t.text.of == of)
                        else {
                            return Ok(None);
                        };
                        let by = ecad_model::Pt::new(p.x - now.text.at.x, p.y - now.text.at.y);
                        let (kind, key) = match of {
                            TextOf::ConnectionPoint(t) => (TextKind::PointLabel, ecad_electrical::devices::texts::point_key(doc, t)),
                            TextOf::Rating => (TextKind::Description, None),
                            _ => (TextKind::Tag, None),
                        };
                        Ok(ecad_electrical::devices::text_place::snap_anchor(doc, rep, kind, key.as_ref(), by, &crate::styles::draw::LOOK))
                    })
                    .ok()
                    .flatten()
                };
                if let Some(c) = snap {
                    let q = TextplaceParams { anchor: Some(c), ..TextplaceParams::of(rep, of) };
                    crate::commands::call::<Textplace>(s, q).map_err(|e| other(e.to_string()))?;
                    s.echo(format!("{what} placed at {}. Reset puts it back.", c.word().to_ascii_uppercase()));
                    return Ok(Step::Done);
                }
                let q = TextplaceParams {
                    at: Some(ecad_electrical::commands::input::Point(ecad_model::Pt::new(p.x, p.y))),
                    justify: self.justify,
                    ..TextplaceParams::of(rep, of)
                };
                crate::commands::call::<Textplace>(s, q).map_err(|e| other(e.to_string()))?;
                s.echo(format!("{what} moved. Reset puts it back."));
                Ok(Step::Done)
            }
            (Input::Keyword(k) | Input::Text(k), picked) => {
                let w = k.trim().to_ascii_lowercase();
                if self.asking_justify {
                    let Some(j) = <ecad_model::Justify as Word>::parse(&w) else {
                        return Err(other(ecad_electrical::styles::commands::text::BAD_JUSTIFY));
                    };
                    self.justify = Some(j);
                    self.asking_justify = false;
                    return Ok(Step::Continue);
                }
                match (w.as_str(), picked.is_some()) {
                    ("r" | "reset", false) => {
                        self.reset = true;
                        Ok(Step::Continue)
                    }
                    ("a" | "another", false) if self.wire_label.is_none() && self.length.is_none() => {
                        self.another = true;
                        Ok(Step::Continue)
                    }
                    ("j" | "justify", true) => {
                        self.asking_justify = true;
                        Ok(Step::Continue)
                    }
                    _ => Err(not_a_point(&k)),
                }
            }
            (Input::Enter, _) => Ok(Step::Done),
            _ => Ok(Step::Continue),
        }
    }
}

impl Interactive for TextPlace {
    fn name(&self) -> &'static str {
        "TEXTPLACE"
    }
    fn prompt(&self, _s: &Session) -> Prompt {
        match (&self.picked, self.asking_justify) {
            (_, true) => Prompt::new("Justify (two letters: L, C or R, then T, M or B)", Accept::TEXT),
            (None, _) if self.wire_label.is_some() => Prompt::new("Click the place on its wire", Accept::POINT),
            (None, _) if self.length.is_some() => Prompt::new("Click the place on the cable's cores", Accept::POINT),
            (None, _) if self.another => Prompt::new("Click a wire where its number is to show too", Accept::POINT),
            (None, _) if self.reset => Prompt::new("Pick a tag or label to place automatically again", Accept::POINT),
            (None, _) => Prompt::new("Pick a tag or label to move", Accept::POINT).kw(&["Reset", "Another"]),
            (Some(_), _) => Prompt::new("Place the text (it snaps beside the symbol; Shift: free)", Accept::POINT).kw(&["Justify"]),
        }
    }
    fn input(&mut self, s: &mut Session, i: Input) -> R<Step> {
        safely(s, "textplace", |s| self.step(s, i))
    }
}
