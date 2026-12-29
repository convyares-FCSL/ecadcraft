//! The text tools: Show/Hide Text and Move Text (`textplace`). Like every ECAD form it only collects
//! and resolves values; each click commits the command's JSON form (`showtext`).

use crate::ProjectError;
use ecad_canvas::doc::{Entity, Handle};
use ecad_canvas::geom::{Mat3, Vec2};
use ecad_canvas::{Accept, Input, Interactive, Prompt, Session, Step};
use ecad_model::Word;
use ecad_model::{DeviceId, Form, PageId, RepresentationId, Route, Subject};

use crate::pointer::pick::{can_start, in_range, pick, read};
use crate::project::Mapped;
use crate::properties::forms::{R, Safe, not_a_point, other, safely};
use crate::styles::commands::{ShowLevelWord, Showtext, ShowtextParams};
use ecad_electrical::commands::input::OUT_OF_RANGE;
use ecad_electrical::devices::texts::TextOf;
use ecad_electrical::styles::commands::text::ShownAt;
use ecad_electrical::styles::commands::text_places::{PlacedText, Textplace, TextplaceParams};
use ecad_electrical::wires::labels::{Which, WireLabel};
use ecad_model::look::{ShowAs, ShownText, TextKind};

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
    Text {
        rep: RepresentationId,
        of: TextOf,
        component: Option<DeviceId>,
        symbol: bool,
        shown: bool,
        page: PageId,
    },
    Symbol {
        rep: RepresentationId,
        component: DeviceId,
        page: PageId,
        tag_hidden: bool,
    },
    /// A wire, by its number, which is then hidden, or by its line, whose number is shown again.
    Wire {
        wire: ecad_model::WireId,
        on_number: bool,
    },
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
                Some(Mapped::Label(wire)) => Ok(Picked::Wire { wire, on_number: true }),
                Some(Mapped::Item(i)) => match doc.representation_of_item(i) {
                    Some((rep, r)) => match r.subject {
                        Subject::Route(r) if let Some(wire) = ecad_electrical::wires::routes::wire_of_route(doc, r) => {
                            Ok(Picked::Wire { wire, on_number: false })
                        }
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

    /// Hide wire `wire`'s number, or show it again.
    fn change_number(s: &mut Session, wire: ecad_model::WireId, hide: bool) -> R<Step> {
        let show = if hide { ShowAs::No } else { ShowAs::Yes };
        let mut params = ShowtextParams::new(ShownText::WireLabel, Some(show));
        params.wire = Some(wire);
        let v = crate::commands::call::<Showtext>(s, params).map_err(|e| other(e.to_string()))?;
        let words = |doc: &_| ecad_electrical::styles::commands::text::showtext_echo(doc, ShownAt::Wire, v.changed, ShownText::WireLabel, show, None);
        let words = read(s, |p, _| Ok(words(p.ledger.document()))).unwrap_or_default();
        s.echo(words);
        Ok(Step::Continue)
    }

    /// The texts on the line a click named: a line beside a symbol may hold two.
    fn texts_of(of: TextOf, symbol: bool) -> &'static [ShownText] {
        match of {
            _ if !symbol => &[ShownText::LocationLabel],
            TextOf::Tag => &[ShownText::Tag],
            TextOf::ConnectionPoint(_) => &[ShownText::PointLabel],
            TextOf::Name => &[ShownText::ContinuationName],
            TextOf::Places | TextOf::Reference => &[ShownText::Reference],
            TextOf::ManufacturerPartNo => &[ShownText::Manufacturer, ShownText::ManufacturerPartNo],
            TextOf::LocationAndFunction => &[ShownText::DeviceLocation, ShownText::Function],
            TextOf::ChannelNo => &[ShownText::ChannelNumber],
            TextOf::Caption => &[ShownText::ManufacturerPartNo],
            TextOf::Description | TextOf::Slot(_) | TextOf::Rating | TextOf::Address | TextOf::ChannelText => &[ShownText::Description],
        }
    }

    fn change(&self, s: &mut Session, picked: Picked) -> R<Step> {
        let (rep, component, page, kinds, show) = match picked {
            Picked::Wire { wire, on_number } => return Self::change_number(s, wire, on_number),
            Picked::Text { rep, of, component, symbol, shown, page } => {
                (rep, component, page, Self::texts_of(of, symbol), if shown { ShowAs::No } else { ShowAs::Yes })
            }
            Picked::Symbol { tag_hidden: false, .. } => return Err(other(NOTHING_HIDDEN)),
            Picked::Symbol { rep, component, page, .. } => (rep, Some(component), page, &[ShownText::Tag][..], ShowAs::Yes),
        };
        for kind in kinds {
            self.change_one(s, *kind, show, (rep, component, page))?;
        }
        Ok(Step::Continue)
    }

    fn change_one(&self, s: &mut Session, kind: ShownText, show: ShowAs, of: (RepresentationId, Option<DeviceId>, PageId)) -> R<()> {
        let (rep, component, page) = of;
        let mut params = ShowtextParams::new(kind, Some(show));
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
            ShowLevelWord::Wire => ShownAt::Wire,
            ShowLevelWord::Cable | ShowLevelWord::Project => ShownAt::Elsewhere,
        };
        let words =
            read(s, |p, _| Ok(ecad_electrical::styles::commands::text::showtext_echo(p.ledger.document(), at, v.changed, kind, show, component)))
                .unwrap_or_default();
        s.echo(words);
        Ok(())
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

/// A wire label being moved: it, its line, and what it is drawn as.
struct Number {
    label: WireLabel,
    route: Route,
    parts: Vec<Handle>,
}

#[derive(Default)]
pub(crate) struct TextPlace {
    /// Reset (keyword before the pick): the next pick removes the stored place.
    reset: bool,
    picked: Option<(RepresentationId, TextOf, String)>,
    /// Another (keyword before the pick): each wire clicked shows its number there too.
    another: bool,
    /// A wire label picked: its line, and which of the line's labels it is.
    wire_label: Option<Number>,
    /// A cable's length picked.
    length: Option<ecad_model::CableId>,
    /// A justification typed after **Justify**.
    justify: Option<ecad_model::Justify>,
    asking_justify: bool,
    /// Straight (keyword before the pick): the text moves straight up, down, left or right.
    straight: bool,
    slide: Option<Slide>,
}

/// A text sliding straight: where it was picked, where it stands and what is drawn of it.
struct Slide {
    picked_at: ecad_model::Pt,
    stands_at: ecad_model::Pt,
    parts: Vec<Handle>,
}

impl Slide {
    /// How far it goes with the pointer at `to`: along the axis the pointer went further on, in whole millimetres.
    fn by(&self, to: ecad_model::Pt) -> ecad_model::Pt {
        let (dx, dy) = ((to.x - self.picked_at.x).round(), (to.y - self.picked_at.y).round());
        if dx.abs() >= dy.abs() { ecad_model::Pt::new(dx, 0.0) } else { ecad_model::Pt::new(0.0, dy) }
    }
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

    /// The text `of` symbol `rep`, picked at `at`, held to slide straight: with a tag go the lines under it.
    fn slide_of(s: &Session, rep: RepresentationId, of: TextOf, at: ecad_model::Pt) -> Option<Slide> {
        let with = |x: TextOf| x == of || (x.in_tag_block() && of.in_tag_block());
        let drawn: Vec<Handle> = s.doc().ok()?.model.iter().filter(|e| e.kind.text().is_some()).map(|e| e.handle).collect();
        read(s, |p, page| {
            let doc = p.ledger.document();
            let text = crate::devices::draw::all_texts_on_page(doc, page).into_iter().find(|t| t.text.rep == rep && t.text.of == of);
            let Some(map) = p.pages.get(&page).map(|v| &v.map) else { return Ok(None) };
            let own = |h: &Handle| map.tag_text_of(*h).is_some_and(|(r, x)| r == rep && with(x));
            Ok(text.map(|t| Slide { picked_at: at, stands_at: t.text.at, parts: drawn.into_iter().filter(own).collect() }))
        })
        .ok()
        .flatten()
    }

    /// The wire label drawn as `h`.
    fn number_of(s: &Session, h: Handle) -> Option<Number> {
        read(s, |p, page| {
            let doc = p.ledger.document();
            let Some(map) = p.pages.get(&page).map(|v| &v.map) else { return Ok(None) };
            let Some((rep, number)) = map.label_rep(h) else { return Ok(None) };
            let label = crate::wires::draw::labels_on_page(doc, page).into_iter().find(|l| l.rep == rep && l.which.number() == number);
            Ok(label.and_then(|label| Some(Number { route: label.route(doc)?.clone(), label, parts: map.label_parts(h) })))
        })
        .ok()
        .flatten()
    }

    /// The cable whose length is drawn as `h`.
    fn length_of(s: &Session, h: Handle) -> R<Option<ecad_model::CableId>> {
        read(s, |p, page| Ok(p.pages.get(&page).and_then(|v| v.map.length_of(h)))).map_err(other)
    }

    /// Move text with the wire's number drawn as `h` held; `None` when `h` is none.
    pub(crate) fn holding(s: &Session, h: Handle) -> Option<R<TextPlace>> {
        let number = Self::number_of(s, h)?;
        let mut out = TextPlace::default();
        Some(out.hold(number).map(|_| out))
    }

    /// Hold the wire label `n`: it follows the pointer until the next click.
    fn hold(&mut self, n: Number) -> R<Step> {
        if matches!(n.label.which, Which::End(_)) {
            return Err(other(ecad_electrical::styles::commands::text_places::END_STAYS));
        }
        self.wire_label = Some(n);
        Ok(Step::Continue)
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
            Which::Stretch(x) => (None, Some(x.n)),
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
                if let Some(n) = &self.wire_label {
                    let on = n.label.slid(&n.route, at).and_then(|(along, _)| n.route.point_at(along)).map(|(_, _, p)| p);
                    let (rep, which) = (n.label.rep, n.label.which);
                    return Self::place_wire_label(s, rep, which, Some(on.unwrap_or(at)));
                }
                if let Some(cable) = self.length {
                    return Self::place_length(s, cable, Some(at));
                }
                let h = pick(s, p).ok_or_else(|| other(if self.another { CLICK_A_WIRE } else { PICK_TO_MOVE }))?;
                if self.another {
                    return Self::number_there_too(s, h, at);
                }
                if let Some(n) = Self::number_of(s, h) {
                    if self.reset {
                        return Self::place_wire_label(s, n.label.rep, n.label.which, None);
                    }
                    return self.hold(n);
                }
                if let Some(cable) = Self::length_of(s, h)? {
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
                if self.straight {
                    self.slide = Self::slide_of(s, rep, of, at);
                }
                self.picked = Some((rep, of, what));
                Ok(Step::Continue)
            }
            (Input::Point(p), Some((rep, of, what))) => {
                if let Some(slide) = &self.slide {
                    let by = slide.by(ecad_model::Pt::new(p.x, p.y));
                    let to = ecad_model::Pt::new(slide.stands_at.x + by.x, slide.stands_at.y + by.y);
                    let q = TextplaceParams { at: Some(ecad_electrical::commands::input::Point(to)), ..TextplaceParams::of(rep, of) };
                    crate::commands::call::<Textplace>(s, q).map_err(|e| other(e.to_string()))?;
                    s.echo(format!("{what} moved. Reset puts it back."));
                    return Ok(Step::Done);
                }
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
                    ("r" | "reset", _) if let Some(n) = &self.wire_label => {
                        let (rep, which) = (n.label.rep, n.label.which);
                        Self::place_wire_label(s, rep, which, None)
                    }
                    ("r" | "reset", false) => {
                        self.reset = true;
                        Ok(Step::Continue)
                    }
                    ("a" | "another", false) if self.wire_label.is_none() && self.length.is_none() => {
                        self.another = true;
                        Ok(Step::Continue)
                    }
                    ("s" | "straight", false) if self.wire_label.is_none() && self.length.is_none() => {
                        self.straight = true;
                        Ok(Step::Continue)
                    }
                    ("j" | "justify", true) if self.slide.is_none() => {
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
            (None, _) if self.wire_label.is_some() => Prompt::new("Click its new place on the wire", Accept::POINT).kw(&["Reset"]),
            (None, _) if self.length.is_some() => Prompt::new("Click the place on the cable's cores", Accept::POINT),
            (None, _) if self.another => Prompt::new("Click a wire where its number is to show too", Accept::POINT),
            (None, _) if self.reset => Prompt::new("Pick a tag or label to place automatically again", Accept::POINT),
            (None, _) if self.straight => Prompt::new("Pick a tag or label to slide", Accept::POINT),
            (None, _) => Prompt::new("Pick a tag or label to move", Accept::POINT).kw(&["Reset", "Another", "Straight"]),
            (Some(_), _) if self.slide.is_some() => Prompt::new("Click how far: straight up or down, or left or right", Accept::POINT),
            (Some(_), _) => Prompt::new("Place the text (it snaps beside the symbol; Shift: free)", Accept::POINT).kw(&["Justify"]),
        }
    }
    /// With one wire's number, or one cable's length, selected, it is the one that moves.
    fn begin(&mut self, s: &mut Session) -> R<Step> {
        let selected = s.selection();
        let Some(&first) = selected.first() else { return Ok(Step::Continue) };
        if let Some(n) = Self::number_of(s, first).filter(|n| selected.iter().all(|h| n.parts.contains(h))) {
            return self.hold(n);
        }
        if selected.len() == 1 {
            self.length = Self::length_of(s, first)?;
        }
        Ok(Step::Continue)
    }
    fn input(&mut self, s: &mut Session, i: Input) -> R<Step> {
        safely(s, "textplace", |s| self.step(s, i))
    }
    fn title(&self) -> Option<&'static str> {
        self.wire_label.as_ref().map(|_| "Move wire number").or(self.straight.then_some("Scoot"))
    }
    fn leaves(&self, _s: &Session) -> Vec<Handle> {
        let number = self.wire_label.as_ref().map(|n| &n.parts);
        number.or(self.slide.as_ref().map(|t| &t.parts)).cloned().unwrap_or_default()
    }
    /// The number, or the text that slides, where a click would put it.
    fn preview_objects(&self, s: &Session, cursor: Vec2) -> Vec<Entity> {
        let to = ecad_model::Pt::new(cursor.x, cursor.y);
        let number = self.wire_label.as_ref().and_then(|n| Some((&n.parts, n.label.slid(&n.route, to)?.1)));
        let slid = number.or(self.slide.as_ref().map(|t| (&t.parts, t.by(to))));
        let (Some((parts, by)), Ok(d)) = (slid, s.doc()) else { return Vec::new() };
        let by = Mat3::translate(Vec2::new(by.x, by.y));
        let moved = |e: &std::sync::Arc<Entity>| {
            let mut e = Entity::clone(e);
            e.kind.transform(&by);
            e
        };
        parts.iter().filter_map(|h| d.entity(*h)).map(moved).collect()
    }
}
