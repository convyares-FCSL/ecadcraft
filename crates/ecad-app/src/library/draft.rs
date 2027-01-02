//! The symbol builder's draft: the symbol being drawn, as temporary state that
//! is not a project page. No transaction, no history, nothing in the file: its own undo and redo,
//! kept in eframe storage under [`DRAFTS_KEY`] (at most [`MAX_DRAFTS`] per project) so leaving the
//! workspace or a crash does not lose it. **Save** is the only write, through `symbolnew`,
//! `symboledit` or `makesymbol` with [`Draft::params`].
//!
//! Pure data and rules: no egui, no project lock. The rules themselves are the commands'
//! ([`symbol_rules::problems`]), so the builder and the JSON form refuse in the same words.

use crate::AppError;
use crate::library::builder::slot_height;
use crate::library::panel_side::PanelSide;
use crate::library::smart::{self, Contacts, Repeat, Roles};
use crate::library::works::{self, Works};
use crate::sketch::Drawn;
use ecad_model::geometry::units::Degrees;
use ecad_model::geometry::units::Radians;
use ecad_model::objects::fields::FieldId;
use ecad_text_macros::tr;
use std::collections::{BTreeMap, BTreeSet};

use ecad_electrical::symbols::commands::{self as symbol_rules, Content};
use ecad_electrical::symbols::graphics::POINT_GRID_MM;
use ecad_electrical::symbols::offers::{Offer, offers_for, on_point_grid, same};
use ecad_engine::sketch::{From, Made, Piece};
use ecad_model::{ConnectionPointDef, DefinitionId, Document, Graphic, PointKey, Primitive, Pt, TextHAlign, TextSlot, TextVAlign};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// The eframe storage key of the drafts.
pub const DRAFTS_KEY: &str = "symbol_drafts";
/// Most drafts kept per project (the oldest goes first).
pub(crate) const MAX_DRAFTS: usize = 8;
/// Most undo steps a draft keeps.
pub(crate) const MAX_UNDO: usize = 200;
/// The builder's drawing grid (`ecad.builder-grid-minor`), millimetres.
pub const GRID_MM: f64 = 2.5;
/// A new text's height, millimetres.
pub const TEXT_MM: f64 = 2.5;
/// The name field's placeholder: a new draft has no name yet.
pub(crate) const NEW_NAME: &str = "New symbol";

/// Where the draft came from, which says how Save writes it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub enum Source {
    /// Library ▸ New symbol: Save is `symbolnew`.
    #[default]
    New,
    /// Edit symbol on a version (hex IDs): Save opens the review, then `symboledit`.
    Edit {
        definition: DefinitionId,
        version: u64,
        /// The edited symbol is a built-in starter: Save makes a project copy.
        builtin: bool,
        /// The placed copy the builder was opened from, if any (its page is where Back goes).
        rep: Option<ecad_model::RepresentationId>,
    },
    /// Make symbol from plain geometry on a page: Save is `makesymbol`.
    Make {
        page: String,
        page_number: String,
        handles: Vec<u64>,
        /// The page point the draft's (0, 0) sits on.
        at: [f64; 2],
        /// Replace the drawing on the page with the new symbol (on by default).
        replace: bool,
    },
    /// Promote a drawn component: its drawing and points are kept as they are.
    Promote {
        component: String,
        tag: String,
        /// The page point of the draft's (0, 0): promotion takes slots as page points.
        #[serde(default)]
        at: [f64; 2],
    },
}

/// The part of a draft its undo steps over.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct Shape {
    pub graphics: Vec<Graphic>,
    pub points: Vec<ConnectionPointDef>,
    pub slots: Vec<TextSlot>,
    pub offers: Vec<Offer>,
    /// What each graphic and point does when there are more.
    #[serde(default)]
    pub roles: Roles,
    #[serde(default)]
    pub repeat: Option<Repeat>,
    #[serde(default)]
    pub contacts: Option<Contacts>,
    #[serde(default)]
    pub works: Works,
    #[serde(default)]
    pub stands: PanelSide,
}

/// One symbol being drawn.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct Draft {
    /// Its number among the project's drafts (storage only).
    pub id: u64,
    pub source: Source,
    pub name: String,
    pub key: String,
    pub prefix: String,
    /// What its type letter stands for, once typed here; `None` leaves the project's words.
    #[serde(default)]
    pub letter_words: Option<String>,
    pub description: String,
    pub rating: String,
    /// `join: part` (a part of a named device) instead of a device of its own.
    pub part: bool,
    /// A device of it works one way round only: Checks reports one whose + and - are swapped.
    #[serde(default)]
    pub has_polarity: bool,
    /// Which drawing it is made for.
    #[serde(default)]
    pub drawn_for: ecad_model::DrawnFor,
    /// The type and the search words of the symbol it was opened from, saved as they were.
    #[serde(default)]
    pub family: String,
    #[serde(default)]
    pub aliases: String,
    /// A new symbol drawn from another (hex definition ID): `symbolnew {from}`, so the copy is the same kind of thing.
    #[serde(default)]
    pub from: Option<String>,
    pub shape: Shape,
    /// What it held when opened (Cancel asks only when it changed).
    pub start: Shape,
    /// The details as opened (name, key, prefix, description, rating, part).
    start_details: [String; 5],
    start_part: bool,
    #[serde(default)]
    start_has_polarity: bool,
    #[serde(default)]
    start_drawn_for: ecad_model::DrawnFor,
    /// What is selected, as [`Drawn`] counts them.
    #[serde(skip)]
    pub selected: BTreeSet<usize>,
    #[serde(skip)]
    undo: Vec<Shape>,
    #[serde(skip)]
    redo: Vec<Shape>,
}

/// A point's label as it stands beside the symbol: its alignment point and its capitals' height in millimetres.
#[derive(Debug, Clone, PartialEq)]
pub struct PointLabelAt {
    pub text: String,
    pub at: Pt,
    pub height: f64,
    pub h: TextHAlign,
    pub v: TextVAlign,
}

/// A row of the Missing list: which item, in the rules' words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Missing {
    /// What the rule is about: what its button does.
    pub item: symbol_rules::ProblemItem,
    pub text: String,
}

/// The device texts a slot may show, in chip order, with the sample each draws.
pub(crate) const SLOT_TEXTS: [(&str, &str, &str); 8] = [
    ("tag", "Tag", "-K01"),
    ("description", "Description", "Description"),
    ("rating", "Rating", "10 A"),
    ("manufacturer_part_no", FieldId::ManufacturerPartNo.label(), FieldId::ManufacturerPartNo.label()),
    ("manufacturer", FieldId::PartMaker.label(), FieldId::PartMaker.label()),
    ("supplier_part_no", FieldId::PartOrderCode.label(), FieldId::PartOrderCode.label()),
    ("function", "Function", "Function"),
    ("location", "Location", "+L1"),
];

/// The texts of a reference arrow, which has these and no device's, the same way (the first two labels are messages' ids).
const ARROW_TEXTS: [(&str, &str, &str); 3] =
    [("wire_number", "wires.detail.number", "24V-03"), ("reference_place", "printed.place", "102/C2"), ("description", "Description", "TO PSU")];

/// The chip label of slot text `text`.
pub(crate) fn slot_label(text: &str) -> String {
    SLOT_TEXTS.iter().chain(&ARROW_TEXTS).find(|(t, _, _)| *t == text).map_or_else(|| text.to_string(), |(_, l, _)| crate::text::label(l).to_string())
}

/// The sample slot text `text` draws in the builder.
pub(crate) fn slot_sample(text: &str, prefix: &str, arrow: bool) -> String {
    if text == "tag" {
        let p = if prefix.trim().is_empty() { "K" } else { prefix.trim() };
        return format!("-{p}01");
    }
    let mut texts = (if arrow { &ARROW_TEXTS[..] } else { &[] }).iter().chain(&SLOT_TEXTS);
    texts.find(|(t, _, _)| *t == text).map_or_else(|| text.to_string(), |(_, _, s)| s.to_string())
}

/// `g` moved by `d`.
pub fn moved(g: &Primitive, d: Pt) -> Primitive {
    symbol_rules::shifted(g, Pt::new(-d.x, -d.y))
}

/// The lowest number no point of `points` has as its key.
fn free_key(points: &[ConnectionPointDef]) -> PointKey {
    (1..).map(|n: u32| PointKey::Def(n.to_string())).find(|k| !points.iter().any(|p| p.key == *k)).unwrap_or_else(|| PointKey::def("1"))
}

/// Why a point can't be at `at` among `points`, of which it is number `except`.
fn refusal_among(points: &[ConnectionPointDef], at: Pt, except: Option<usize>) -> Option<String> {
    if !on_point_grid(at) {
        return Some(tr!("library.draft.a_point_goes_on_the_grid", grid = fmt_mm(POINT_GRID_MM).to_string()));
    }
    let there = points.iter().enumerate().find(|(i, p)| Some(*i) != except && same(p.at, at));
    there.map(|(_, p)| tr!("library.draft.point_key_is_already_here", key = p.key.to_string()))
}

/// The shapes, the points, then the slots.
impl Drawn for Draft {
    fn pieces(&self) -> Vec<Piece> {
        let sh = &self.shape;
        let points = sh.points.iter().map(|p| Primitive::Point { at: p.at });
        let slots = sh.slots.iter().map(|s| {
            let word = s.text.word();
            Primitive::Text {
                at: s.at,
                height: slot_height(&word),
                rotation: s.rotation,
                value: slot_sample(&word, &self.prefix, self.is_arrow()),
                halign: s.h,
                valign: s.v,
                width: None,
            }
        });
        sh.graphics.iter().map(|g| g.shape.clone()).chain(points).chain(slots).map(Piece::shape).collect()
    }

    fn put(&mut self, made: Vec<Made>) -> Result<Vec<usize>, AppError> {
        let was = &self.shape;
        let mut now = Shape {
            repeat: was.repeat.clone(),
            contacts: was.contacts.clone(),
            works: was.works.clone(),
            stands: was.stands.clone(),
            ..Shape::default()
        };
        let (g, p) = (was.graphics.len(), was.points.len());
        let mut places = Vec::with_capacity(made.len());
        // Where each shape is now: an offer names its text by its place.
        let mut kept = BTreeMap::new();
        for Made { from, shape } in made {
            let (of, copy) = match from {
                From::Kept(i) => (Some(i), false),
                From::Copy(i) => (Some(i), true),
                From::New => (None, true),
            };
            let point = of.and_then(|i| was.points.get(i.checked_sub(g)?));
            let slot = of.and_then(|i| was.slots.get(i.checked_sub(g + p)?));
            match (point, slot, shape) {
                (Some(point), _, Primitive::Point { at }) => {
                    let next = if copy { ConnectionPointDef { key: free_key(&now.points), label: None, ..point.clone() } } else { point.clone() };
                    let role = of.and_then(|i| smart::role_at(&was.roles.points, i.checked_sub(g)?));
                    smart::set_role_at(&mut now.roles.points, now.points.len(), role);
                    places.push(Picked::Point(now.points.len()));
                    now.points.push(ConnectionPointDef { at, ..next });
                }
                (_, Some(_), _) if copy => return Err(AppError::refused(tr!("library.edit_tools.a_device_text_has_one_slot"))),
                (_, Some(slot), Primitive::Text { at, rotation, halign, valign, .. }) => {
                    places.push(Picked::Slot(now.slots.len()));
                    now.slots.push(TextSlot { at, rotation, h: halign, v: valign, ..slot.clone() });
                }
                (_, _, shape) => {
                    if let From::Kept(i) = from {
                        kept.insert(i, now.graphics.len());
                    }
                    let role = of.and_then(|i| smart::role_at(&was.roles.graphics, i));
                    smart::set_role_at(&mut now.roles.graphics, now.graphics.len(), role);
                    places.push(Picked::Graphic(now.graphics.len()));
                    let hidden_in = of.and_then(|i| was.graphics.get(i)).map(|g| g.hidden_in.clone()).unwrap_or_default();
                    now.graphics.push(Graphic { shape, hidden_in });
                }
            }
        }
        if self.fixed_drawing() && (now.graphics != was.graphics || now.points != was.points) {
            return Err(AppError::refused(tr!("library.builder.a_promoted_drawing_keeps_its_shapes")));
        }
        if now.points.len() > symbol_rules::MAX_POINTS {
            return Err(AppError::refused(tr!("library.edit_tools.too_many_points")));
        }
        for (i, point) in now.points.iter().enumerate() {
            if !was.points.contains(point)
                && let Some(why) = refusal_among(&now.points, point.at, Some(i))
            {
                return Err(AppError::refused(why));
            }
        }
        now.offers = was.offers.clone();
        now.offers.retain_mut(|o| match o {
            Offer::Slot { graphic, .. } => kept.get(graphic).map(|at| *graphic = *at).is_some(),
            Offer::Point { .. } => true,
        });
        self.step();
        self.shape = now;
        Ok(places.into_iter().filter_map(|w| self.place_of(w)).collect())
    }

    /// A symbol's shapes have no colour or thickness of their own: only a text's height is given.
    fn give_look(&mut self, from: usize, to: usize) -> Result<(), AppError> {
        let height = |i: usize| match self.shape.graphics.get(i).map(|g| &g.shape) {
            Some(Primitive::Text { height, .. }) => Ok(*height),
            _ => Err(AppError::refused(tr!("library.edit_tools.only_a_text_has_properties"))),
        };
        let (given, had) = (height(from)?, height(to)?);
        if given != had {
            self.step();
            if let Some(Primitive::Text { height, .. }) = self.shape.graphics.get_mut(to).map(|g| &mut g.shape) {
                *height = given;
            }
        }
        Ok(())
    }

    fn selected(&mut self) -> &mut BTreeSet<usize> {
        &mut self.selected
    }

    fn undo(&mut self) -> bool {
        Draft::undo(self)
    }

    fn redo(&mut self) -> bool {
        Draft::redo(self)
    }
}

/// Whether point `p` is protective earth: what it says, or else its key.
pub fn is_earth(p: &ConnectionPointDef) -> bool {
    p.earth.unwrap_or_else(|| ecad_electrical::symbols::is_earth_key(&p.key))
}

impl Draft {
    /// An empty draft (Library ▸ New symbol): no name yet, join `device`.
    pub fn new() -> Self {
        Draft::default()
    }

    /// A draft of stored content `c` (Edit symbol, or a promoted drawing) from `source`.
    pub fn of_content(c: &Content, source: Source) -> Self {
        let get = |k: ecad_model::SymbolDefault| c.defaults.get(k).unwrap_or_default();
        let mut d = Draft {
            source,
            name: c.name.clone(),
            key: get(ecad_model::SymbolDefault::Key),
            prefix: get(ecad_model::SymbolDefault::Prefix),
            letter_words: None,
            description: get(ecad_model::SymbolDefault::Description),
            rating: get(ecad_model::SymbolDefault::Rating),
            part: c.defaults.join == Some(ecad_model::Join::Part),
            has_polarity: c.defaults.has_polarity,
            drawn_for: c.drawn_for.unwrap_or_default(),
            family: get(ecad_model::SymbolDefault::Family),
            aliases: get(ecad_model::SymbolDefault::Aliases),
            shape: shape_of(c),
            ..Draft::default()
        };
        d.mark_start();
        d
    }

    /// A draft of page geometry `prims` (Make symbol): moved so its bounding box's
    /// centre is on the nearest grid point at (0, 0), with the offers for it. `scale`: how large the page draws a symbol.
    pub fn of_geometry(prims: &[Primitive], scale: f64, page: String, page_number: String, handles: Vec<u64>) -> Self {
        let o = symbol_rules::grid_origin(prims, POINT_GRID_MM * scale);
        let frame = ecad_model::Placement { origin: o, scale, ..Default::default() };
        let graphics: Vec<Primitive> = prims.iter().map(|g| ecad_electrical::symbols::graphics::in_frame(g, &frame)).collect();
        let offers = offers_for(&graphics);
        let graphics = graphics.into_iter().map(Into::into).collect();
        let mut d = Draft {
            source: Source::Make { page, page_number, handles, at: [o.x, o.y], replace: true },
            shape: Shape { graphics, offers, ..Shape::default() },
            ..Draft::default()
        };
        d.mark_start();
        d
    }

    /// Remember what it holds now as what it was opened with.
    pub fn mark_start(&mut self) {
        self.start = self.shape.clone();
        self.start_details = self.details();
        self.start_part = self.part;
        self.start_has_polarity = self.has_polarity;
        self.start_drawn_for = self.drawn_for;
    }

    fn details(&self) -> [String; 5] {
        [self.name.clone(), self.key.clone(), self.prefix.clone(), self.description.clone(), self.rating.clone()]
    }

    /// Whether it changed since it was opened (Cancel asks first only then).
    pub fn changed(&self) -> bool {
        self.shape != self.start
            || self.details() != self.start_details
            || self.letter_words.is_some()
            || self.part != self.start_part
            || self.has_polarity != self.start_has_polarity
            || self.drawn_for != self.start_drawn_for
    }

    /// The name it is shown by: its name, else "New symbol".
    pub fn shown_name(&self) -> &str {
        if self.name.trim().is_empty() { crate::text::label(NEW_NAME) } else { self.name.trim() }
    }

    /// Whether its drawing and points come from the page as they are (a promoted component).
    pub fn fixed_drawing(&self) -> bool {
        matches!(self.source, Source::Promote { .. })
    }

    // ------------------------------------------------------------ undo

    /// Keep the shape as it is now as an undo step, before a change.
    pub fn step(&mut self) {
        self.undo.push(self.shape.clone());
        if self.undo.len() > MAX_UNDO {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    /// Undo the last change of the draft (Ctrl+Z in the builder).
    pub fn undo(&mut self) -> bool {
        let Some(s) = self.undo.pop() else { return false };
        self.redo.push(std::mem::replace(&mut self.shape, s));
        self.selected.clear();
        true
    }

    /// Redo (Ctrl+Y in the builder).
    pub fn redo(&mut self) -> bool {
        let Some(s) = self.redo.pop() else { return false };
        self.undo.push(std::mem::replace(&mut self.shape, s));
        self.selected.clear();
        true
    }

    // ------------------------------------------------------------ edits

    /// Add a shape.
    pub fn add_graphic(&mut self, g: Primitive) {
        self.step();
        self.shape.graphics.push(g.into());
    }

    /// The key the next point gets: the lowest number not used yet.
    pub fn next_point_key(&self) -> PointKey {
        free_key(&self.shape.points)
    }

    /// Why a point cannot go at `at`, if it cannot; `except` is a point
    /// being moved.
    pub fn point_refusal(&self, at: Pt, except: Option<usize>) -> Option<String> {
        refusal_among(&self.shape.points, at, except)
    }

    /// Add a connection point at `at`: its index, or the refusal.
    ///
    /// # Errors
    /// Off the point grid, or on another point.
    pub fn add_point(&mut self, at: Pt) -> Result<usize, AppError> {
        if let Some(r) = self.point_refusal(at, None) {
            return Err(AppError::refused(r));
        }
        if self.shape.points.len() >= symbol_rules::MAX_POINTS {
            return Err(AppError::refused(format!("The symbol has too many connection points ({} at most).", symbol_rules::MAX_POINTS)));
        }
        let key = self.next_point_key();
        self.step();
        self.shape.points.push(ConnectionPointDef { key, label: None, at, accepts: Default::default(), polarity: None, role: None, earth: None });
        Ok(self.shape.points.len() - 1)
    }

    /// Set point `i`'s default label (empty: none). A label that is not a valid connection point
    /// name (too long, a hidden character) is not applied.
    pub fn set_label(&mut self, i: usize, label: &str) {
        let l = label.trim();
        let new = if l.is_empty() {
            None
        } else {
            let Ok(t) = ecad_model::PointLabel::new(l) else { return };
            Some(t)
        };
        if self.shape.points.get(i).is_some_and(|p| p.label != new) {
            self.step();
            if let Some(p) = self.shape.points.get_mut(i) {
                p.label = new;
            }
        }
    }

    /// Set how many wires point `i` takes.
    ///
    /// # Errors
    /// Text that is not a whole number, or a number no point takes.
    pub fn set_wires(&mut self, i: usize, text: &str) -> Result<(), AppError> {
        let Some(p) = self.shape.points.get(i) else { return Ok(()) };
        let name = tr!("library.draft.point_key", key = p.key.to_string());
        let accepts = crate::inspector::points::typed_wires(&name, text)
            .and_then(|n| ecad_electrical::devices::commands::point_wires::wires_taken(&name, n).map_err(AppError::from))?;
        if p.accepts != accepts {
            self.step();
            if let Some(p) = self.shape.points.get_mut(i) {
                p.accepts = accepts;
            }
        }
        Ok(())
    }

    /// Set whether point `i` is the + or the - of a DC device.
    pub fn set_polarity(&mut self, i: usize, polarity: Option<ecad_model::Polarity>) {
        if self.shape.points.get(i).is_some_and(|p| p.polarity != polarity) {
            self.step();
            if let Some(p) = self.shape.points.get_mut(i) {
                p.polarity = polarity;
            }
        }
    }

    /// Set whether point `i` is protective earth.
    pub fn set_earth(&mut self, i: usize, earth: bool) {
        if self.shape.points.get(i).is_some_and(|p| is_earth(p) != earth) {
            self.step();
            if let Some(p) = self.shape.points.get_mut(i) {
                p.earth = Some(earth);
            }
        }
    }

    /// Set the side of its device point `i` is on.
    pub fn set_role(&mut self, i: usize, role: Option<ecad_model::PointRole>) {
        if self.shape.points.get(i).is_some_and(|p| p.role != role) {
            self.step();
            if let Some(p) = self.shape.points.get_mut(i) {
                p.role = role;
            }
        }
    }

    /// Set the sides of a protective device's poles in one step: the points it is fed at, and those that feed its load.
    pub fn set_poles(&mut self, poles: &ecad_electrical::symbols::poles::Poles) {
        self.step();
        for p in &mut self.shape.points {
            let label = p.label.as_ref().map_or_else(|| p.key.to_string(), ToString::to_string);
            if poles.fed_at.contains(&label) {
                p.role = Some(ecad_model::PointRole::Supply);
            } else if poles.feeds.contains(&label) {
                p.role = Some(ecad_model::PointRole::Output);
            }
        }
    }

    /// Whether it draws a reference arrow: its type says so. One is a drawing aid, so it has no tag, prefix or device texts.
    pub fn is_arrow(&self) -> bool {
        self.family == ecad_model::Word::word(ecad_model::SymbolFamily::References)
    }

    /// The texts it may have a slot for, in chip order, each with its label and its sample.
    pub(crate) fn slot_choices(&self) -> &'static [(&'static str, &'static str, &'static str)] {
        if self.is_arrow() { &ARROW_TEXTS } else { &SLOT_TEXTS }
    }

    /// The slot texts already used (greyed in the chips).
    pub fn used_slot_texts(&self) -> Vec<&str> {
        self.shape
            .slots
            .iter()
            .filter_map(|s| match s.text.word() {
                std::borrow::Cow::Borrowed(w) => Some(w),
                std::borrow::Cow::Owned(_) => None,
            })
            .collect()
    }

    /// Add a slot for device text `text` at `at`.
    ///
    /// # Errors
    /// The text has a slot already, or there are as many slots as allowed.
    pub fn add_slot(&mut self, text: &str, at: Pt) -> Result<usize, AppError> {
        let slot = ecad_model::SlotText::parse(text).ok_or_else(|| AppError::refused(format!("{text} is not a device text.")))?;
        if self.shape.slots.iter().any(|s| s.text == slot) {
            return Err(AppError::refused(format!("The {} already has a slot.", slot_label(text))));
        }
        if self.shape.slots.len() >= symbol_rules::MAX_SLOTS {
            return Err(AppError::refused(format!("The symbol has too many text slots ({} at most).", symbol_rules::MAX_SLOTS)));
        }
        self.step();
        self.shape.slots.push(TextSlot { text: slot, at, h: TextHAlign::Left, v: TextVAlign::Baseline, rotation: Radians(0.0) });
        Ok(self.shape.slots.len() - 1)
    }

    /// Turn slot `i` by 90° (R).
    pub fn turn_slot(&mut self, i: usize) {
        if self.shape.slots.get(i).is_none() {
            return;
        }
        self.step();
        if let Some(s) = self.shape.slots.get_mut(i) {
            let quarter = std::f64::consts::FRAC_PI_2;
            let r = s.rotation.0 + quarter;
            s.rotation = Radians(if r >= 2.0 * std::f64::consts::PI - 1e-9 { 0.0 } else { r });
        }
    }

    /// Step slot `i`'s horizontal (H) or vertical (V) alignment.
    pub fn step_align(&mut self, i: usize, horizontal: bool) {
        if self.shape.slots.get(i).is_none() {
            return;
        }
        self.step();
        if let Some(s) = self.shape.slots.get_mut(i) {
            if horizontal {
                s.h = match s.h {
                    TextHAlign::Left => TextHAlign::Center,
                    TextHAlign::Center => TextHAlign::Right,
                    TextHAlign::Right => TextHAlign::Left,
                };
            } else {
                s.v = match s.v {
                    TextVAlign::Baseline => TextVAlign::Bottom,
                    TextVAlign::Bottom => TextVAlign::Middle,
                    TextVAlign::Middle => TextVAlign::Top,
                    TextVAlign::Top => TextVAlign::Baseline,
                };
            }
        }
    }

    /// Move the origin to `at`: everything shifts so `at` is (0, 0). A
    /// made symbol's page point moves with it, so it is replaced where it was drawn.
    pub fn set_origin(&mut self, at: Pt) {
        if at.x.abs() < 1e-9 && at.y.abs() < 1e-9 {
            return;
        }
        self.step();
        let d = Pt::new(-at.x, -at.y);
        let sh = &mut self.shape;
        sh.graphics = sh.graphics.iter().map(|g| Graphic { shape: moved(&g.shape, d), hidden_in: g.hidden_in.clone() }).collect();
        for p in &mut sh.points {
            p.at = Pt::new(p.at.x + d.x, p.at.y + d.y);
        }
        for s in &mut sh.slots {
            s.at = Pt::new(s.at.x + d.x, s.at.y + d.y);
        }
        if let Some(contacts) = &mut sh.contacts {
            contacts.at = [contacts.at[0] + d.x, contacts.at[1] + d.y];
        }
        for o in &mut sh.offers {
            match o {
                Offer::Point { at } | Offer::Slot { at, .. } => *at = Pt::new(at.x + d.x, at.y + d.y),
            }
        }
        if let Source::Make { at: page_at, .. } = &mut self.source {
            *page_at = [page_at[0] + at.x, page_at[1] + at.y];
        }
    }

    /// Delete shape, point or slot `what`.
    pub fn delete(&mut self, what: Picked) {
        self.step();
        self.selected.clear();
        let sh = &mut self.shape;
        match what {
            Picked::Graphic(i) if i < sh.graphics.len() => {
                sh.graphics.remove(i);
                smart::forget_at(&mut sh.roles.graphics, i);
                // A slot offer names its text by index.
                sh.offers.retain(|o| !matches!(o, Offer::Slot { graphic, .. } if *graphic == i));
                for o in &mut sh.offers {
                    if let Offer::Slot { graphic, .. } = o
                        && *graphic > i
                    {
                        *graphic -= 1;
                    }
                }
            }
            Picked::Point(i) if i < sh.points.len() => {
                sh.points.remove(i);
                smart::forget_at(&mut sh.roles.points, i);
            }
            Picked::Slot(i) if i < sh.slots.len() => {
                sh.slots.remove(i);
            }
            Picked::Offer(i) if i < sh.offers.len() => {
                sh.offers.remove(i);
            }
            _ => {}
        }
    }

    /// The one thing selected.
    pub fn selected_one(&self) -> Option<Picked> {
        self.selected.first().filter(|_| self.selected.len() == 1).and_then(|i| self.picked(*i))
    }

    pub fn is_selected(&self, what: Picked) -> bool {
        self.place_of(what).is_some_and(|i| self.selected.contains(&i))
    }

    /// Select `what` alone.
    pub fn select(&mut self, what: Picked) {
        self.selected = self.place_of(what).into_iter().collect();
    }

    /// Piece `i`: the shapes come first, then the points, then the slots.
    fn picked(&self, i: usize) -> Option<Picked> {
        let (g, p) = (self.shape.graphics.len(), self.shape.points.len());
        match i {
            _ if i < g => Some(Picked::Graphic(i)),
            _ if i < g + p => Some(Picked::Point(i - g)),
            _ => (i < g + p + self.shape.slots.len()).then_some(Picked::Slot(i - g - p)),
        }
    }

    fn place_of(&self, what: Picked) -> Option<usize> {
        let (g, p) = (self.shape.graphics.len(), self.shape.points.len());
        match what {
            Picked::Graphic(i) => Some(i),
            Picked::Point(i) => Some(g + i),
            Picked::Slot(i) => Some(g + p + i),
            Picked::Offer(_) => None,
        }
    }

    /// Accept offer `i`: a point is added, a slot replaces its text.
    ///
    /// # Errors
    /// The point or slot is refused (on another point, a slot already there).
    pub fn accept(&mut self, i: usize) -> Result<(), AppError> {
        let Some(o) = self.shape.offers.get(i).cloned() else { return Ok(()) };
        self.selected.clear();
        match o {
            Offer::Point { at } => {
                self.add_point(at)?;
            }
            Offer::Slot { at, graphic, .. } => {
                self.add_slot("tag", at)?;
                // The text is the slot now: it goes from the drawing.
                if let (Some(Primitive::Text { halign, valign, .. }), Some(s)) =
                    (self.shape.graphics.get(graphic).map(|g| g.shape.clone()), self.shape.slots.last_mut())
                {
                    s.h = halign;
                    s.v = valign;
                }
                if graphic < self.shape.graphics.len() {
                    self.shape.graphics.remove(graphic);
                    smart::forget_at(&mut self.shape.roles.graphics, graphic);
                }
                for x in &mut self.shape.offers {
                    if let Offer::Slot { graphic: g, .. } = x
                        && *g > graphic
                    {
                        *g -= 1;
                    }
                }
            }
        }
        // The add above kept the undo step; the offer goes with it.
        if i < self.shape.offers.len() {
            self.shape.offers.remove(i);
        }
        Ok(())
    }

    /// Accept every offer (Details' "Accept all"); the first refusal stops it.
    ///
    /// # Errors
    /// An offer's refusal.
    pub fn accept_all(&mut self) -> Result<(), AppError> {
        while !self.shape.offers.is_empty() {
            self.accept(0)?;
        }
        Ok(())
    }

    // ------------------------------------------------------------ the commands

    /// The defaults it saves.
    fn defaults(&self) -> BTreeMap<String, String> {
        let mut d = BTreeMap::new();
        for (k, v) in [
            ("key", &self.key),
            ("prefix", &self.prefix),
            ("description", &self.description),
            ("rating", &self.rating),
            ("family", &self.family),
            ("aliases", &self.aliases),
        ] {
            if !v.trim().is_empty() {
                d.insert(k.to_string(), v.trim().to_string());
            }
        }
        d.insert("join".to_string(), if self.part { "part" } else { "device" }.to_string());
        if self.has_polarity {
            d.insert(ecad_model::SymbolDefault::HasPolarity.word().to_string(), ecad_model::naming::words::flag_word(true).to_string());
        }
        d
    }

    /// [`Draft::defaults`] as the symbol stores them.
    fn typed_defaults(&self) -> ecad_model::SymbolDefaults {
        let mut d = ecad_model::SymbolDefaults::default();
        for (k, v) in self.defaults() {
            if let Some(which) = ecad_model::SymbolDefault::of_word(&k) {
                // The draft writes only `device` or `part` for `join`; every other value is text.
                let _ = d.set(which, &v);
            }
        }
        d
    }

    /// The symbol as it is saved: with its repeats and its contacts, at rest.
    pub fn made(&self) -> Shape {
        works::made(&self.shape, None)
    }

    /// The content the commands check and save.
    pub fn content(&self) -> Content {
        let made = self.made();
        let panel = self.shape.stands.stored(&made.points);
        Content {
            name: self.name.trim().to_string(),
            graphics: made.graphics,
            points: made.points,
            slots: self.shape.slots.clone(),
            defaults: self.typed_defaults(),
            bridges: None,
            device_type: ecad_model::DeviceType::General,
            behaviour: works::behaviour(&self.shape).ok().flatten(),
            states: None,
            smart: smart::stored(&self.shape),
            panel: Some(panel),
            drawn_for: Some(self.drawn_for),
        }
    }

    /// The labels of its points as a page of `doc` writes them beside the symbol placed upright, each with its height. Of what repeats, the first.
    pub(crate) fn point_labels(&self, doc: &Document) -> Vec<PointLabelAt> {
        use ecad_electrical::devices::texts::{TagSizes, TextOf, texts_for};
        use ecad_model::look::{Look as _, TextKind};
        let look = &ecad_engine::styles::draw::LOOK;
        let once = Shape { repeat: self.shape.repeat.clone().map(|r| Repeat { count: 1, ..r }), ..self.shape.clone() };
        let labels: Vec<(TextOf, String, Pt)> =
            works::made(&once, None).points.iter().filter_map(|p| Some((TextOf::Tag, p.label.as_ref()?.to_string(), p.at))).collect();
        let Ok(def) = (Content { name: self.shown_name().to_string(), ..self.content() }).definition() else { return Vec::new() };
        let width = |v: &str| look.text_width(doc, TextKind::PointLabel, v);
        texts_for(&def, &ecad_model::Placement::default(), None, &labels, TagSizes::of(doc, look), &width, &|_| false)
            .into_iter()
            .map(|(_, text, at, height, h, v)| PointLabelAt { text, at, height, h, v })
            .collect()
    }

    /// The Missing list: the commands' own rules in the language shown, each with its item. `lineage`
    /// is the lineage being saved (its own key may be kept).
    pub fn missing(&self, doc: &Document, lineage: Option<ecad_model::DefinitionId>) -> Vec<Missing> {
        let grid = !self.fixed_drawing();
        symbol_rules::problems(&self.content(), &symbol_rules::Rules { doc, lineage, grid })
            .into_iter()
            .map(|p| Missing { item: p.item, text: crate::text::said(&p.said) })
            .chain(
                self.shape
                    .stands
                    .is_half_a_size()
                    .then(|| Missing { item: symbol_rules::ProblemItem::Other, text: tr!("library.panel.half_a_size").to_string() }),
            )
            .chain(works::behaviour(&self.shape).err().map(|e| Missing { item: symbol_rules::ProblemItem::Other, text: e.to_string() }))
            .collect()
    }

    /// `params` with what its type letter stands for, when that was typed here and the symbol has a letter.
    pub(crate) fn with_letter_words(&self, mut params: Value) -> Value {
        if let Some(w) = self.letter_words.as_ref().filter(|_| !self.part && !self.prefix.trim().is_empty()) {
            params["letter_words"] = json!(w.trim());
        }
        params
    }

    /// The JSON form's content fields (`name`, `key`, `graphics`, `points`, `slots`, `defaults`).
    pub fn params(&self) -> Value {
        // What was drawn once, each with what it does when there are more.
        let stored = smart::stored(&self.shape).unwrap_or_else(|| smart::as_drawn(&self.shape));
        let graphics: Vec<ecad_file::records::Graphic> =
            stored.graphics.iter().map(|g| ecad_file::records::Graphic::once(&g.piece, g.more)).collect();
        let points: Vec<Value> = stored
            .points
            .iter()
            .map(|once| {
                let p = &once.piece;
                let (wires, more) = (p.accepts.get(), once.more);
                json!({"key": p.key, "label": p.label, "at": [p.at.x, p.at.y], "wires": wires, "polarity": p.polarity, "role": p.role, "earth": p.earth, "more": more})
            })
            .collect();
        let slots: Vec<Value> = self
            .shape
            .slots
            .iter()
            .map(|s| json!({"text": s.text, "at": [s.at.x, s.at.y], "h": s.h, "v": s.v, "rotation": Degrees::from(s.rotation).0}))
            .collect();
        let mut params = json!({
            "name": self.name.trim(), "key": self.key.trim(), "graphics": graphics, "points": points, "slots": slots,
            "defaults": self.defaults(), "panel": self.shape.stands.stored(&self.made().points), "drawn_for": self.drawn_for,
        });
        if self.shape.repeat.is_some() || self.shape.contacts.is_some() {
            params["smart"] = json!(ecad_file::records::Smart::from(&stored));
        }
        // One that can't be said keeps Save waiting (`missing`).
        if let Ok(Some(behaviour)) = works::behaviour(&self.shape) {
            params["behaviour"] = json!(behaviour);
        }
        params
    }
}

/// The drawing of stored content `c`: of a symbol that draws itself what was drawn once, with its options.
fn shape_of(c: &Content) -> Shape {
    let mut shape = Shape { slots: c.slots.clone(), ..Shape::default() };
    match &c.smart {
        Some(s) => {
            shape.graphics = s.graphics.iter().map(|g| g.piece.clone()).collect();
            shape.points = s.points.iter().map(|p| p.piece.clone()).collect();
            shape.roles = Roles { graphics: s.graphics.iter().map(|g| g.more).collect(), points: s.points.iter().map(|p| p.more).collect() };
            shape.repeat.clone_from(&s.repeat);
        }
        None => (shape.graphics, shape.points) = (c.graphics.clone(), c.points.clone()),
    }
    shape.stands = c.panel.as_ref().map(PanelSide::of).unwrap_or_default();
    works::read(&mut shape, &c.behaviour.clone().unwrap_or_default(), c.smart.as_ref().and_then(|s| s.contacts));
    shape
}

/// What a shape click picked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Picked {
    Graphic(usize),
    Point(usize),
    Slot(usize),
    Offer(usize),
}

/// `5` for 5.0, `2.5` for 2.5.
pub fn fmt_mm(d: f64) -> String {
    let r = (d * 1000.0).round() / 1000.0;
    if r.fract() == 0.0 { format!("{r:.0}") } else { format!("{r}") }
}

/// The drafts of every project, as stored.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Drafts {
    pub by_project: BTreeMap<String, Vec<Draft>>,
}

impl Drafts {
    /// The stored drafts, or none when the value cannot be read.
    pub fn from_stored(stored: Option<&str>) -> Self {
        stored.and_then(|s| serde_json::from_str(s).ok()).unwrap_or_default()
    }

    /// The text to store.
    pub fn to_stored(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }

    /// Keep `d` for `project` (replacing the draft with its id), at most [`MAX_DRAFTS`].
    pub fn keep(&mut self, project: &str, d: &Draft) {
        let list = self.by_project.entry(project.to_string()).or_default();
        list.retain(|x| x.id != d.id);
        list.push(d.clone());
        while list.len() > MAX_DRAFTS {
            list.remove(0);
        }
    }

    /// Forget draft `id` of `project` (saved or discarded).
    pub fn forget(&mut self, project: &str, id: u64) {
        if let Some(list) = self.by_project.get_mut(project) {
            list.retain(|x| x.id != id);
        }
    }

    /// The project's drafts, oldest first.
    pub fn of(&self, project: &str) -> &[Draft] {
        self.by_project.get(project).map_or(&[], Vec::as_slice)
    }

    /// A draft id not used for `project`.
    pub fn next_id(&self, project: &str) -> u64 {
        self.of(project).iter().map(|d| d.id).max().map_or(1, |m| m + 1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(a: (f64, f64), b: (f64, f64)) -> Primitive {
        Primitive::Line { a: Pt::new(a.0, a.1), b: Pt::new(b.0, b.1) }
    }

    #[test]
    fn a_point_off_the_grid_or_on_another_is_refused_in_the_rules_words() {
        let mut d = Draft::new();
        assert_eq!(d.add_point(Pt::new(2.5, 0.0)), Err(crate::AppError::refused("A point goes on the 5 mm grid.")));
        assert_eq!(d.add_point(Pt::new(5.0, 0.0)), Ok(0));
        assert_eq!(d.add_point(Pt::new(5.0, 0.0)), Err(crate::AppError::refused("Point 1 is already here.")));
        assert_eq!(d.add_point(Pt::new(5.0, 5.0)), Ok(1));
        assert_eq!(d.shape.points[1].key, "2");
    }

    #[test]
    fn undo_and_redo_step_the_draft_only() {
        let mut d = Draft::new();
        d.add_graphic(line((0.0, 0.0), (10.0, 0.0)));
        d.add_point(Pt::new(0.0, 0.0)).ok();
        assert!(d.undo());
        assert!(d.shape.points.is_empty());
        assert!(d.redo());
        assert_eq!(d.shape.points.len(), 1);
        assert!(d.changed());
    }

    #[test]
    fn origin_moves_everything_and_a_made_symbol_keeps_its_page_spot() {
        let mut d = Draft::of_geometry(&[line((100.0, 100.0), (120.0, 100.0))], 1.0, "p".into(), "3".into(), vec![1]);
        let Source::Make { at, .. } = d.source.clone() else { panic!() };
        assert_eq!(at, [110.0, 100.0]);
        d.set_origin(Pt::new(-10.0, 0.0));
        assert_eq!(d.shape.graphics[0].path_ends().map(|(a, _)| a), Some(Pt::new(0.0, 0.0)));
        let Source::Make { at, .. } = d.source.clone() else { panic!() };
        assert_eq!(at, [100.0, 100.0]);
    }

    #[test]
    fn drafts_keep_at_most_eight_per_project() {
        let mut s = Drafts::default();
        for id in 1..=10 {
            let d = Draft { id, ..Draft::new() };
            s.keep("p", &d);
        }
        assert_eq!(s.of("p").len(), MAX_DRAFTS);
        assert_eq!(s.of("p").first().map(|d| d.id), Some(3));
        let back = Drafts::from_stored(Some(&s.to_stored()));
        assert_eq!(back.of("p").len(), MAX_DRAFTS);
    }

    #[test]
    fn free_ends_on_the_grid_and_a_tag_like_text_are_offered() {
        let text = Primitive::Text {
            at: Pt::new(12.0, 0.0),
            height: 2.5,
            rotation: Radians(0.0),
            value: "-LS1".into(),
            halign: TextHAlign::Left,
            valign: TextVAlign::Baseline,
            width: None,
        };
        let circle = Primitive::Circle { center: Pt::new(0.0, 15.0), radius: 5.0 };
        // Two leads: one free end each on the grid; the third line ends on the circle.
        let g = vec![line((0.0, -10.0), (0.0, -5.0)), line((0.0, 20.0), (0.0, 25.0)), line((10.0, 15.0), (5.0, 15.0)), circle, text];
        let o = offers_for(&g);
        let points: Vec<Pt> = o.iter().filter_map(|x| if let Offer::Point { at } = x { Some(*at) } else { None }).collect();
        assert!(points.contains(&Pt::new(0.0, -10.0)) && points.contains(&Pt::new(0.0, 25.0)));
        assert!(!points.contains(&Pt::new(5.0, 15.0)), "an end on the circle is not free");
        assert!(o.iter().any(|x| matches!(x, Offer::Slot { text, .. } if text == "-LS1")));
        let mut d = Draft::new();
        d.shape = Shape { graphics: g.into_iter().map(Into::into).collect(), offers: o, ..Shape::default() };
        d.accept_all().unwrap();
        assert!(d.shape.offers.is_empty());
        assert!(d.shape.slots.iter().any(|s| s.text == ecad_model::SlotText::Tag));
        assert!(!d.shape.graphics.iter().any(|g| matches!(g.shape, Primitive::Text { .. })), "the tag text became the slot");
    }
}
