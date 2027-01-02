//! The rules of the symbol builder's commands: `symbolnew`,
//! `symboledit`, `symbolimpact`, `symbolupdate`, `symboldelete` and `makesymbol`, and placing a project symbol.
//! Each function reads the document and returns the ops to commit and what to report; the engine
//! crate's shims read the parameters, find the selection on the page, commit and answer in JSON.
//!
//! # Semantics
//! - A project symbol is an embedded definition whose origin is [`PROJECT_SYMBOLS`]: its
//!   lineage is `origin.definition`, its version `origin.library_seq`. Every save that changes
//!   content embeds a new version; saving the newest version's content again is refused.
//! - An update rewrites placed copies by connection-point **key**: component,
//!   terminal and wire IDs are kept; a wired point that moves takes its wire end with it.
//! - Not here: the builder's drawing, drafts and the review drawer; "update available" in
//!   Properties and Devices; the page's selection and every JSON form.

use ecad_model::PointKey;
use ecad_model::geometry::units::Radians;
use ecad_model::objects::smart::Draws;
use std::collections::{BTreeMap, BTreeSet};

use ecad_model::{
    ConnectionPoint, ConnectionPointDef, ConnectionPointId, Definition, DefinitionId, Device, DeviceId, Document, Form, Graphic, IdAllocator, Item,
    ItemId, ItemKind, Ledger, Noun, Op, Origin, PageId, Placement, Primitive, Pt, Representation, RepresentationId, Style, Subject, SymbolInstance,
    TextHAlign, TextSlot, TextVAlign,
};

use crate::checks::Sentence;
use crate::defaults::symbols::Field;
use crate::devices::tags::TagHigh;
use crate::error::CmdError;
use crate::symbols;
use crate::symbols::graphics::in_frame;
pub use crate::symbols::graphics::shifted;
use crate::symbols::project::{PROJECT_SYMBOLS, Version};
use ecad_model::Join;
use ecad_model::objects::behaviour::{Behaviour, SymbolStates};

/// Most shapes a symbol holds.
pub(crate) const MAX_SHAPES: usize = 4000;
/// Most connection points a symbol holds.
pub const MAX_POINTS: usize = 512;
/// Most text slots a symbol holds.
pub const MAX_SLOTS: usize = 16;
/// Coordinates of a symbol stay within this many millimetres of its origin.
pub(crate) const MAX_EXTENT: f64 = 1000.0;
/// Most characters of a symbol's name.
pub const MAX_NAME: usize = 64;
/// Most copies one update or impact names.
pub(crate) const MAX_COPIES: usize = 100_000;
/// Most vertices of one polyline in a symbol.
const MAX_VERTICES: usize = 10_000;
/// Most characters of a point's key or label.
const MAX_POINT_TEXT: usize = 32;
/// Positions closer than this are one spot.
const TOL: f64 = 1e-6;

// ---------------------------------------------------------------- content

/// What a symbol holds, as given to a command.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Content {
    pub name: String,
    pub graphics: Vec<Graphic>,
    pub points: Vec<ConnectionPointDef>,
    pub slots: Vec<TextSlot>,
    pub defaults: ecad_model::SymbolDefaults,
    /// Its points joined inside; `None` leaves them as the symbol it is a version or a copy of joins them
    /// ([`joined_inside`]).
    pub bridges: Option<Vec<Vec<PointKey>>>,
    /// What a device this symbol starts is.
    pub device_type: ecad_model::DeviceType,
    /// What the device it draws does in a circuit; `None` leaves it as the symbol it is a version or a copy of says it.
    pub behaviour: Option<Behaviour>,
    /// The states it can be drawn in; `None` as for `behaviour`.
    pub states: Option<SymbolStates>,
    /// What it is made of, where it draws itself: `graphics` and `points` are then worked out of it.
    pub smart: Option<ecad_model::objects::smart::Smart>,
    /// How its device stands on a panel; `None` as for `behaviour`.
    pub panel: Option<ecad_model::PanelSide>,
    /// Which drawing it is made for; `None` as for `behaviour`.
    pub drawn_for: Option<ecad_model::DrawnFor>,
}

impl Content {
    /// Its key (`defaults.key`), trimmed.
    pub fn key(&self) -> Option<&str> {
        self.defaults.key.as_ref().map(|k| k.as_str())
    }

    /// The definition this content makes, with no origin.
    ///
    /// # Errors
    /// Its name is empty, longer than a definition name may be, or holds a hidden character.
    pub fn definition(&self) -> Result<Definition, CmdError> {
        let name = ecad_model::DefinitionName::new(&self.name).map_err(|e| CmdError::refused(format!("The symbol's name: {e}.")))?;
        Ok(Definition {
            name,
            origin: None,
            graphics: self.graphics.clone(),
            connection_points: self.points.clone(),
            bridges: self.bridges.clone().unwrap_or_default(),
            texts: self.slots.clone(),
            defaults: self.defaults.clone(),
            derived_from: None,
            device_type: self.device_type.clone(),
            // Declared when a version is made ([`version_definition`]).
            part_role: ecad_model::PartRole::Other,
            behaviour: Box::new(self.behaviour.clone().unwrap_or_default()),
            states: Box::new(self.states.clone().unwrap_or_default()),
            smart: self.smart.clone().map(Box::new),
            panel: Box::new(self.panel.clone().unwrap_or_default()),
            drawn_for: self.drawn_for.unwrap_or_default(),
        })
    }

    /// The content of a stored definition.
    pub fn of(d: &Definition) -> Self {
        Content {
            name: d.name.to_string(),
            graphics: d.graphics.clone(),
            points: d.connection_points.clone(),
            slots: d.texts.clone(),
            defaults: d.defaults.clone(),
            bridges: Some(d.bridges.clone()),
            device_type: d.device_type.clone(),
            behaviour: Some(Behaviour::clone(&d.behaviour)),
            states: Some(SymbolStates::clone(&d.states)),
            smart: d.smart.as_deref().cloned(),
            panel: Some((*d.panel).clone()),
            drawn_for: Some(d.drawn_for),
        }
    }

    /// It with every point that is earth in `d` for another reason than its key saying so itself, so that what is made from it keeps that.
    pub fn saying_earth(mut self, d: &Definition) -> Content {
        for p in self.points.iter_mut().filter(|p| p.earth.is_none() && !crate::symbols::is_earth_key(&p.key)) {
            p.earth = crate::symbols::seeds_pe(d, &p.key).then_some(true);
        }
        self
    }
}

/// A connection point as given: its key, label, position and how many wires it takes.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct PointInput {
    pub key: Option<String>,
    pub label: Option<String>,
    pub at: Option<Pt>,
    pub wires: Option<u64>,
    pub polarity: Option<ecad_model::Polarity>,
    pub role: Option<ecad_model::PointRole>,
    pub earth: Option<bool>,
}

/// A text slot as given.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct SlotInput {
    pub text: Option<String>,
    pub at: Option<Pt>,
    pub h: TextHAlign,
    pub v: TextVAlign,
    pub rotation: Radians,
}

/// The content fields of a call, as given (lists already bounded by the reader).
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct ContentInput {
    pub name: Option<String>,
    pub key: Option<String>,
    pub graphics: Vec<Graphic>,
    pub points: Vec<PointInput>,
    pub slots: Vec<SlotInput>,
    pub defaults: BTreeMap<String, String>,
    pub bridges: Option<Vec<Vec<String>>>,
}

/// The content `input` gives: texts trimmed, empty defaults dropped, `key` into the defaults.
/// Shapes and sizes are bounded; [`problems`] applies the rules.
///
/// # Errors
/// A name or polyline over its limit, a point without a key or position or with a number of wires no point takes, a slot without a text
/// or position, or too many defaults, in words.
pub(crate) fn content(input: ContentInput) -> Result<Content, CmdError> {
    let name = input.name.unwrap_or_default().trim().to_string();
    if name.len() > MAX_NAME * 4 {
        return Err(CmdError::refused(format!("The name is too long ({MAX_NAME} characters at most).")));
    }
    if input.graphics.iter().any(|g| matches!(&g.shape, Primitive::Polyline { vertices, .. } if vertices.len() > MAX_VERTICES)) {
        return Err(CmdError::refused(format!("A polyline has too many vertices ({MAX_VERTICES} at most).")));
    }
    let mut c = Content { name, graphics: input.graphics, ..Content::default() };
    for p in input.points {
        let key = p.key.map(|k| k.trim().to_string()).ok_or(CmdError::refused("Each point needs a `key`."))?;
        let key = PointKey::parse(&key).map_err(|e| CmdError::refused(format!("{e}.")))?;
        let label = p.label.as_deref().map(str::trim).filter(|l| !l.is_empty()).map(crate::devices::point_label).transpose()?;
        let at = p.at.ok_or_else(|| CmdError::refused(format!("Point {key} needs `at` [x, y].")))?;
        let accepts = p.wires.map(|n| crate::devices::commands::point_wires::wires_taken(&format!("Point {key}"), n)).transpose()?;
        c.points.push(ConnectionPointDef {
            key,
            label,
            at,
            accepts: accepts.unwrap_or_default(),
            polarity: p.polarity,
            role: p.role,
            earth: p.earth,
        });
    }
    for s in input.slots {
        let word = s.text.map(|t| t.trim().to_string()).ok_or(CmdError::refused("Each slot needs a `text`."))?;
        let text = ecad_model::SlotText::parse(&word)
            .ok_or_else(|| CmdError::refused(format!("A slot places a device text; {} is not one.", word.chars().take(64).collect::<String>())))?;
        let at = s.at.ok_or_else(|| CmdError::refused(format!("The {text} slot needs `at` [x, y].")))?;
        c.slots.push(TextSlot { text, at, h: s.h, v: s.v, rotation: s.rotation });
    }
    if input.defaults.len() > ecad_model::SymbolDefault::ALL.len() {
        return Err(CmdError::refused("`defaults` holds too many values."));
    }
    for (k, v) in input.defaults {
        let which =
            ecad_model::SymbolDefault::of_word(k.trim()).ok_or_else(|| CmdError::refused(format!("A symbol has no default {}.", k.trim())))?;
        c.defaults.set(which, &v).map_err(|e| CmdError::refused(e.to_string()))?;
    }
    if let Some(k) = input.key.as_deref().map(str::trim).filter(|k| !k.is_empty()) {
        c.defaults.set(ecad_model::SymbolDefault::Key, k).map_err(|e| CmdError::refused(e.to_string()))?;
    }
    let group = |g: Vec<String>| g.into_iter().map(|k| PointKey::parse(k.trim()).map_err(|e| CmdError::refused(format!("{e}.")))).collect();
    c.bridges = input.bridges.map(|b| b.into_iter().map(group).collect::<Result<_, _>>()).transpose()?;
    Ok(c)
}

fn finite_in(p: Pt) -> bool {
    p.is_finite() && p.x.abs() <= MAX_EXTENT && p.y.abs() <= MAX_EXTENT
}

fn text_ok(t: &str, max: usize) -> bool {
    !t.is_empty() && t.chars().count() <= max && !t.chars().any(char::is_control)
}

/// Whether `p` is on the point grid of `grid` millimetres.
fn on_grid(p: Pt, grid: f64) -> bool {
    let on = |x: f64| ((x / grid).round() * grid - x).abs() < 1e-6;
    on(p.x) && on(p.y)
}

/// What a check needs to know besides the content.
pub struct Rules<'a> {
    pub doc: &'a Document,
    /// The lineage being saved, whose own key may be kept.
    pub lineage: Option<DefinitionId>,
    /// Points must sit on the point grid (not for a promoted drawing, whose points stay exactly
    /// where its wires end).
    pub grid: bool,
}

impl Rules<'_> {
    /// Whether `key` is one of the program's that the symbol being saved has already: a library draws it so for the project's standard.
    fn is_own_key(&self, key: &str) -> bool {
        let Some(saved) = self.lineage.and_then(|l| symbols::project::newest(self.doc, l)) else { return false };
        symbols::catalogue::drawn_from(saved.def).is_some() && saved.key().is_some_and(|k| k.eq_ignore_ascii_case(key))
    }
}

/// What a broken symbol rule is about: the part of the symbol that fixes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProblemItem {
    /// The symbol's name.
    Name,
    /// The symbol's own key.
    Key,
    /// The tag prefix.
    Prefix,
    /// It has no connection point.
    Point,
    /// It has no tag slot.
    Slot,
    /// Anything else (a point's or slot's own problem, a default, a shape).
    Other,
}

/// A rule a symbol's content breaks: what it is about, and its words.
#[derive(Debug, Clone, PartialEq)]
pub struct Problem {
    pub item: ProblemItem,
    pub said: Sentence,
}

impl std::fmt::Display for Problem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.said.fmt(f)
    }
}

/// The rules of a symbol's content, in the builder's order; every rule the content breaks, with
/// what it is about. Empty when it may be saved.
pub fn problems(c: &Content, rules: &Rules<'_>) -> Vec<Problem> {
    let mut out = Vec::new();
    let mut push = |item: ProblemItem, said: Sentence| out.push(Problem { item, said });
    if c.name.is_empty() || c.name.chars().any(char::is_control) {
        push(ProblemItem::Name, Sentence::new("A symbol needs a name."));
    } else if c.name.chars().count() > MAX_NAME {
        push(ProblemItem::Name, Sentence::new("The name is too long ({most} characters at most).").with("most", MAX_NAME.to_string()));
    }
    match c.key() {
        None => push(ProblemItem::Key, Sentence::new("A symbol needs a key.")),
        Some(k) if !symbols::project::valid_key(k) => {
            push(
                ProblemItem::Key,
                Sentence::new("The key {key} is not a key: up to {most} letters, digits, - and _.")
                    .with("key", k)
                    .with("most", symbols::project::MAX_KEY.to_string()),
            );
        }
        Some(k) if symbols::catalogue::by_key(k).is_some() && !rules.is_own_key(k) => {
            push(ProblemItem::Key, Sentence::new("The key {key} is a built-in symbol's; choose another.").with("key", k))
        }
        Some(k) => {
            if let Some(v) = symbols::project::project_by_key(rules.doc, k).filter(|v| Some(v.lineage) != rules.lineage) {
                push(
                    ProblemItem::Key,
                    Sentence::new("The key {key} is used by {symbol}; choose another.").with("key", k).with("symbol", v.def.name.to_string()),
                );
            }
        }
    }
    // A contact table's base symbol (`contact_no`…) is no device's: it needs no prefix.
    let table = c.key().is_some_and(symbols::table_rows::is_table_key);
    // A reference arrow is a drawing aid: it has no tag either, and its points are always the same two.
    let arrow = c.defaults.family == Some(ecad_model::SymbolFamily::References);
    let part = table || arrow || c.defaults.join == Some(ecad_model::Join::Part);
    if arrow && let Err(e) = crate::continuations::check_arrow_points(&c.points) {
        push(ProblemItem::Other, Sentence::subject(e.to_string()));
    }
    match c.defaults.prefix.as_ref().map(|p| p.as_str()) {
        Some(px) if crate::devices::valid_prefix(px).is_none() => {
            push(ProblemItem::Prefix, Sentence::new("{prefix} is not a tag prefix (letters only, for example B).").with("prefix", px))
        }
        None if !part => push(ProblemItem::Prefix, Sentence::new("A symbol of its own device needs a tag prefix (for example B).")),
        _ => {}
    }
    for (f, too_long, v) in [
        (
            Field::Description,
            Sentence::new("The description is too long ({most} characters at most)."),
            c.defaults.description.as_ref().map(|t| t.as_str()),
        ),
        (Field::Rating, Sentence::new("The rating is too long ({most} characters at most)."), c.defaults.rating.as_ref().map(|t| t.as_str())),
    ] {
        if let Some(v) = v
            && !f.accepts(v)
        {
            push(ProblemItem::Other, too_long.with("most", f.max_chars().to_string()));
        }
    }
    // A default rating reads as the declared group's (ambiguous text is asked).
    if let Some(r) = c.defaults.rating.as_ref().map(|t| t.as_str())
        && let Err(m) = crate::devices::ratings::rated(&c.device_type, "The symbol", Some(r))
    {
        push(ProblemItem::Other, Sentence::subject(m.to_string()));
    }
    let aliases = &c.defaults.aliases;
    if aliases.len() > 8 || aliases.iter().map(|a| a.as_str().chars().count()).sum::<usize>() > 200 {
        push(ProblemItem::Other, Sentence::new("At most 8 aliases."));
    }
    // A table's base symbol connects nothing.
    if c.points.is_empty() && !table {
        push(ProblemItem::Point, Sentence::new("A symbol needs at least one connection point."));
    }
    if !part && !c.slots.iter().any(|s| s.text == ecad_model::SlotText::Tag) {
        push(ProblemItem::Slot, Sentence::new("A symbol needs a tag slot."));
    }
    if let Some(why) = symbols::smart::problem(c, rules.grid.then(|| crate::defaults::symbols::point_grid(rules.doc))) {
        push(ProblemItem::Other, Sentence::subject(why));
    }
    if let Some(why) = symbols::panel_side::problem(c.panel.as_ref(), &c.points) {
        push(ProblemItem::Other, Sentence::subject(why));
    }
    if !c.graphics.iter().all(|g| prim_ok(&g.shape)) {
        push(ProblemItem::Other, Sentence::new("A shape lies outside ±{most} mm or is not a number.").with("most", MAX_EXTENT.to_string()));
    }
    let grid = crate::defaults::symbols::point_grid(rules.doc);
    let mut keys = BTreeSet::new();
    let mut spots: Vec<(Pt, &PointKey)> = Vec::new();
    for p in &c.points {
        if !text_ok(&p.key.to_string(), MAX_POINT_TEXT) || p.label.as_deref().is_some_and(|l| !text_ok(l, MAX_POINT_TEXT)) {
            push(
                ProblemItem::Other,
                Sentence::new("Point {point} needs a short key and label ({most} characters at most).")
                    .with("point", p.key.to_string())
                    .with("most", MAX_POINT_TEXT.to_string()),
            );
            continue;
        }
        if !keys.insert(&p.key) {
            push(ProblemItem::Other, Sentence::new("Two points have the key {key}.").with("key", p.key.to_string()));
        }
        if !finite_in(p.at) {
            push(
                ProblemItem::Other,
                Sentence::new("Point {point} lies outside ±{most} mm.").with("point", p.key.to_string()).with("most", MAX_EXTENT.to_string()),
            );
            continue;
        }
        if rules.grid && !on_grid(p.at, grid) {
            push(
                ProblemItem::Other,
                Sentence::new("A point goes on the {grid} mm grid (point {point}).")
                    .with("grid", mm(grid).to_string())
                    .with("point", p.key.to_string()),
            );
        }
        if let Some((_, k)) = spots.iter().find(|(q, _)| q.near(p.at, TOL)) {
            push(
                ProblemItem::Other,
                Sentence::new("Point {there} is already here (point {point}).").with("there", k.to_string()).with("point", p.key.to_string()),
            );
        }
        spots.push((p.at, &p.key));
    }
    let mut texts = BTreeSet::new();
    for s in &c.slots {
        if !texts.insert(&s.text) {
            push(ProblemItem::Other, Sentence::subject(format!("Two slots place the {}.", s.text)));
        }
        if !finite_in(s.at) || !s.rotation.is_finite() {
            push(ProblemItem::Other, Sentence::subject(format!("The {} slot lies outside ±{MAX_EXTENT} mm.", s.text)));
        }
    }
    // One that draws itself joins the points it has with the most it may draw.
    let with_the_most =
        c.smart.as_ref().filter(|s| s.problem().is_none()).map(|s| s.every_key(&c.behaviour.clone().unwrap_or_default().main)).unwrap_or_default();
    if let Some(k) = c.bridges.iter().flatten().flatten().find(|k| !keys.contains(k) && !with_the_most.contains(k)) {
        push(ProblemItem::Other, Sentence::new("A bridge names point {point}, which the symbol does not have.").with("point", k.to_string()));
    }
    out.dedup();
    out
}

fn prim_ok(p: &Primitive) -> bool {
    let pts: Vec<Pt> = match p {
        Primitive::Line { a, b } => vec![*a, *b],
        Primitive::Polyline { vertices, .. } => vertices.clone(),
        Primitive::Arc { center, radius, start, end } => {
            if !(radius.is_finite() && start.is_finite() && end.is_finite() && *radius <= MAX_EXTENT) {
                return false;
            }
            vec![*center]
        }
        Primitive::Circle { center, radius } => {
            if !(radius.is_finite() && *radius <= MAX_EXTENT) {
                return false;
            }
            vec![*center]
        }
        Primitive::Text { at, height, rotation, value, .. } => {
            if !(height.is_finite() && rotation.is_finite() && *height > 0.0 && *height <= 100.0 && value.chars().count() <= 200) {
                return false;
            }
            vec![*at]
        }
        Primitive::Point { at } => vec![*at],
    };
    pts.into_iter().all(finite_in)
}

/// The first problem as the refusal.
fn refuse_problems(c: &Content, rules: &Rules<'_>) -> Result<(), CmdError> {
    match problems(c, rules).into_iter().next() {
        Some(p) => Err(CmdError::refused(p.to_string())),
        None => Ok(()),
    }
}

/// What `content` that names no bridges joins inside: what the symbol it comes from joins (`from`), of the points it still
/// can have (`points`). A terminal's level is one piece of metal, so a point added to a level of terminal `starter` is joined to it too;
/// where the terminal breaks the net, clamp 2 and those after it are one side.
fn joined_inside(points: &[PointKey], from: &[Vec<PointKey>], starter: Option<&symbols::Starter>) -> Vec<Vec<PointKey>> {
    let mut out: Vec<Vec<PointKey>> =
        from.iter().map(|g| g.iter().filter(|k| points.contains(k)).cloned().collect::<Vec<_>>()).filter(|g| g.len() > 1).collect();
    let Some((ty, _)) = starter.and_then(|s| crate::terminal_strips::terminal_blocks::of_starter(s.key)) else { return out };
    let mut sides: BTreeMap<(u32, bool), Vec<PointKey>> = BTreeMap::new();
    for p in points.iter().filter(|p| p.as_def().is_none()) {
        if let Some((level, clamp)) = ecad_model::connectivity::jumper_bars::level_of_key(Some(p)) {
            sides.entry((level, ty.breaks && clamp < 2)).or_default().push(p.clone());
        }
    }
    for side in sides.into_values().filter(|s| s.len() > 1) {
        match out.iter_mut().find(|g| g.iter().any(|k| side.contains(k))) {
            Some(g) => {
                let more: Vec<PointKey> = side.into_iter().filter(|k| !g.contains(k)).collect();
                g.extend(more);
            }
            None => out.push(side),
        }
    }
    out
}

/// What a symbol's content is a version or a copy of says of it, where the content does not.
#[derive(Default)]
pub(crate) struct Comes {
    /// The built-in it is drawn from.
    pub derived_from: Option<Origin>,
    /// What it is to the code by its key, and not by where it came from.
    is: Option<&'static symbols::Starter>,
    /// What a device of it is.
    pub device_type: ecad_model::DeviceType,
    /// Its points joined inside.
    pub bridges: Vec<Vec<PointKey>>,
    /// What it does in a circuit.
    pub behaviour: Behaviour,
    pub states: SymbolStates,
    /// How its device stands on a panel, and which drawing it is made for.
    pub panel: ecad_model::PanelSide,
    pub drawn_for: ecad_model::DrawnFor,
}

impl Comes {
    fn of(d: &Definition, derived_from: Option<Origin>) -> Comes {
        Comes {
            is: symbols::catalogue::drawn_from(d).filter(|_| derived_from.as_ref().and_then(crate::symbols::project::starter_of_origin).is_none()),
            derived_from,
            device_type: d.device_type.clone(),
            bridges: d.bridges.clone(),
            behaviour: Behaviour::clone(&d.behaviour),
            states: SymbolStates::clone(&d.states),
            panel: (*d.panel).clone(),
            drawn_for: d.drawn_for,
        }
    }
}

/// The definition of version `seq` of `lineage` with `content`, its origin and content hash set. A drawing says nothing of
/// what a device of the symbol is, so content that declares no type takes that of the symbol it `comes` from: a CPU drawn
/// again is still a CPU. In the same way it says nothing of which points are joined inside ([`joined_inside`]).
///
/// # Errors
/// Its content hash could not be computed (not for checked content).
pub(crate) fn version_definition(c: &Content, lineage: DefinitionId, seq: u64, comes: &Comes) -> Result<Definition, CmdError> {
    let mut d = c.definition()?;
    if d.device_type.is_general() {
        d.device_type = comes.device_type.clone();
    }
    let derived_from = comes.derived_from.clone();
    d.derived_from.clone_from(&derived_from);
    let starter = symbols::catalogue::drawn_from(&d);
    // A terminal, a contact or a channel of a library is one by its key alone.
    if let Some(was) = comes.is.filter(|s| starter.is_none() && !matches!(s.kind, symbols::Kind::Fixed { .. })) {
        return Err(CmdError::refused(format!("The key `{}` says what this symbol is. Keep it, and change the symbol itself.", was.key)));
    }
    if c.behaviour.is_none() {
        symbols::smart::goes_on(&mut d, &comes.behaviour);
    }
    if c.bridges.is_none() {
        d.bridges = joined_inside(&d.every_key(), &comes.bridges, starter);
    }
    if c.behaviour.is_none() {
        d.behaviour = Box::new(comes.behaviour.kept_on(&d.every_key()));
        let figures = std::mem::take(&mut d.behaviour.main.figures);
        d.behaviour.main.figures = figures.without_typed(&d.device_type);
    }
    if c.states.is_none() {
        *d.states = comes.states.clone();
    }
    symbols::panel_side::goes_on(&mut d, c.panel.as_ref(), c.drawn_for, (&comes.panel, comes.drawn_for));
    if seq == 1 && d.defaults.family.is_none() {
        // A copy of a built-in takes the type of its starter's group when it is made.
        d.defaults.family = starter.map(|s| s.group);
    }
    d.part_role = crate::symbols::project::project_part_role(&d);
    stamped(d, lineage, seq)
}

/// `d` as version `seq` of `lineage`, if what it says of itself is well formed.
fn stamped(mut d: Definition, lineage: DefinitionId, seq: u64) -> Result<Definition, CmdError> {
    if let Some(why) = d.behaviour.problem(&d.every_key(), &d.device_type) {
        return Err(CmdError::refused(format!("The symbol does not say well what it does: {why}.")));
    }
    if let Some(why) = d.states.problem(&d.graphics, &d.behaviour) {
        return Err(CmdError::refused(format!("The symbol's states: {why}.")));
    }
    let content_hash = ecad_file::definition_hash(&d).map_err(|e| CmdError::refused(format!("The symbol could not be prepared ({e}).")))?;
    d.origin = Some(Origin { library: PROJECT_SYMBOLS, definition: lineage, library_seq: seq, content_hash });
    Ok(d)
}

// ---------------------------------------------------------------- the impact

/// What an update does to one placed copy (as data).
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub rep: RepresentationId,
    pub item: ItemId,
    pub page: PageId,
    /// The device it is of; `None` for a reference arrow.
    pub component: Option<DeviceId>,
    /// The device's tag, or the arrow's name.
    pub tag: String,
    /// The version it shows now.
    pub from: DefinitionId,
    pub changes: Vec<String>,
    /// Why the update cannot be made there, if it cannot.
    pub clash: Option<String>,
    /// A placed built-in (an edited starter's copies), unticked unless asked for.
    pub builtin: bool,
}

/// The placed copies of the definitions in `defs`: (item, its representation), in page order then
/// ID. Through the model's index of symbol items by definition.
fn copies_of(doc: &Document, defs: &[DefinitionId]) -> Vec<(ItemId, RepresentationId, PageId)> {
    let mut out = Vec::new();
    for d in defs {
        for item in doc.items_using(*d) {
            let Some((rid, r)) = doc.representation_of_item(item) else { continue };
            if r.form == Form::Symbol && matches!(r.subject, Subject::Device(_) | Subject::Aid(_)) {
                out.push((item, rid, r.page));
            }
        }
    }
    let order: BTreeMap<PageId, usize> = doc.page_order().iter().enumerate().map(|(i, p)| (*p, i)).collect();
    out.sort_by_key(|(i, r, p)| (order.get(p).copied().unwrap_or(usize::MAX), *r, *i));
    out.dedup();
    out
}

/// The connection point symbol `r` of definition `old` draws for the definition's point `key`.
fn shown_connection_point(doc: &Document, r: &Representation, old: &Definition, key: &PointKey) -> Option<ConnectionPointId> {
    let at = old.connection_points.iter().find(|td| td.key == *key)?.at;
    doc.points_of_symbol(r).into_iter().find(|(_, p)| p.near(at, 1e-9)).map(|(t, _)| t)
}

fn mm(d: f64) -> String {
    let r = (d * 100.0).round() / 100.0;
    if r.fract() == 0.0 { format!("{r:.0}") } else { format!("{r}") }
}

fn wire_words(doc: &Document, t: ConnectionPointId) -> String {
    let names: Vec<String> = doc.ends_at(t).iter().take(3).map(|(c, _)| crate::wires::words::wire_words(doc, *c)).collect();
    match names.len() {
        0 => String::new(),
        1 => format!("wire {}", names.join("")),
        _ => format!("wires {}", names.join(", ")),
    }
}

/// What `r` is to draw of `symbol`: `draws`, or what it draws now as far as `symbol` has it.
fn draws_of(r: &Representation, symbol: &Definition, draws: Option<&Draws>) -> Draws {
    symbol.smart.as_deref().map(|s| draws.unwrap_or(&r.draws).on(s, &symbol.behaviour.main)).unwrap_or_default()
}

/// `symbol` as `r` draws it, or is to draw it.
fn drawn_at<'a>(doc: &Document, r: &Representation, symbol: &'a Definition, draws: Option<&Draws>) -> std::borrow::Cow<'a, Definition> {
    ecad_model::document::pictures::drawn_so(symbol, &draws_of(r, symbol, draws), doc.said_of(r))
}

/// The row of one copy (`item` in `rid`) moving from `old` to `new`.
///
/// `draws`: what it is to draw from now on; left out, what it draws now, as far as `new` has it.
#[allow(clippy::too_many_arguments)]
pub(super) fn row(
    doc: &Document, item: ItemId, rid: RepresentationId, old_id: DefinitionId, old: &Definition, new: &Definition, draws: Option<&Draws>,
) -> Option<Row> {
    let r = doc.representations().get(&rid)?;
    let c = match r.subject {
        Subject::Device(c) => c,
        Subject::Aid(a) => return Some(arrow_row(doc, item, rid, r.page, a, old_id, old, new)),
        Subject::Wire(_) | Subject::Cable(_) | Subject::Route(_) => return None,
    };
    let placement = match &doc.items().get(&item)?.kind {
        ItemKind::Symbol(s) => s.placement,
        ItemKind::Primitive(_) => return None,
    };
    let (old, new) = (&*drawn_at(doc, r, old, None), &*drawn_at(doc, r, new, draws));
    let mut changes = Vec::new();
    let mut clash = None;
    let new_keys: BTreeMap<&PointKey, &ConnectionPointDef> = new.connection_points.iter().map(|t| (&t.key, t)).collect();
    let old_keys: BTreeMap<&PointKey, &ConnectionPointDef> = old.connection_points.iter().map(|t| (&t.key, t)).collect();
    let mut labels_after: BTreeMap<String, usize> = BTreeMap::new();
    for (_, t) in doc.connection_points_of(c) {
        if let Some(l) = &t.label {
            *labels_after.entry(l.to_string()).or_default() += 1;
        }
    }
    let mut page_spots: Option<Vec<(ConnectionPointId, Pt)>> = None;
    for (k, td) in &old_keys {
        let t = shown_connection_point(doc, r, old, k);
        match new_keys.get(k) {
            None => match t {
                Some(t) if doc.has_ends(t) => {
                    clash.get_or_insert_with(|| format!("Point {k} is removed; {} is attached to it.", wire_words(doc, t)));
                }
                // A line that goes nowhere yet is no wire, and lands on it all the same.
                Some(t) if doc.routes_at(t).next().is_some() => {
                    clash.get_or_insert_with(|| format!("Point {k} is removed; a line is attached to it."));
                }
                _ => changes.push(format!("Point {k} removed")),
            },
            Some(nd) => {
                if !nd.at.near(td.at, TOL) {
                    let d = nd.at.dist(td.at);
                    let wired = t.filter(|t| doc.has_ends(*t) || doc.routes_at(*t).next().is_some());
                    match wired {
                        Some(t) => {
                            changes.push(format!("{k} moves {} mm, {} follows", mm(d), wire_words(doc, t)));
                            // Rule 2: onto another point or wire end of the page.
                            let to = placement.apply(nd.at);
                            let spots = page_spots.get_or_insert_with(|| {
                                ecad_model::connectivity::derive::connection_point_positions(doc, r.page)
                                    .into_iter()
                                    .map(|(t, _, p)| (t, p))
                                    .collect()
                            });
                            let ends = crate::wires::routes::loose_ends_at(doc, r.page, to, TOL);
                            if spots.iter().any(|(o, p)| *o != t && p.near(to, TOL)) || !ends.is_empty() {
                                clash.get_or_insert_with(|| format!("Point {k} would move onto another connection on this page."));
                            }
                        }
                        None => changes.push(format!("{k} moves {} mm", mm(d))),
                    }
                }
                if nd.accepts != td.accepts && t.and_then(|t| doc.connection_points().get(&t)).is_some_and(|x| x.accepts == td.accepts) {
                    changes.push(format!("{k} takes {}", crate::cables::slash::wires(nd.accepts.get())));
                }
                if nd.polarity != td.polarity && t.is_some() {
                    changes.push(match nd.polarity {
                        Some(p) => format!("{k} is a {} point", p.sign()),
                        None => format!("{k} is neither + nor -"),
                    });
                }
                if nd.role != td.role && t.is_some() {
                    changes.push(match nd.role {
                        Some(ecad_model::PointRole::Supply) => format!("{k} is on the supply side"),
                        Some(ecad_model::PointRole::Output) => format!("{k} is an output"),
                        None => format!("{k} has no side"),
                    });
                }
                let is_earth = crate::symbols::seeds_pe(new, &nd.key);
                if is_earth != crate::symbols::seeds_pe(old, &td.key) && t.is_some() {
                    changes.push(if is_earth { format!("{k} is earth") } else { format!("{k} is not earth") });
                }
                if nd.label != td.label {
                    let (a, b) = (
                        td.label.as_ref().map_or_else(|| td.key.to_string(), ToString::to_string),
                        nd.label.as_ref().map_or_else(|| nd.key.to_string(), ToString::to_string),
                    );
                    changes.push(format!("label {a} → {b}"));
                    // Rule 3: a relabel that makes two of the device's points share a label.
                    let term = t.and_then(|t| doc.connection_points().get(&t));
                    if term.is_some_and(|x| x.label == td.label)
                        && let Some(nl) = &nd.label
                    {
                        if let Some(ol) = &td.label
                            && let Some(n) = labels_after.get_mut(ol.as_str())
                        {
                            *n = n.saturating_sub(1);
                        }
                        *labels_after.entry(nl.to_string()).or_default() += 1;
                    }
                }
            }
        }
    }
    for k in new_keys.keys().filter(|k| !old_keys.contains_key(*k)) {
        changes.push(format!("Point {k} added"));
        // Another copy of the device has it already: it is the same point.
        if r.connection_points.is_empty() && doc.connection_points_of(c).any(|(_, x)| x.key.as_ref() == Some(*k)) {
            continue;
        }
        if let Some(l) = new_keys.get(k).and_then(|t| t.label.as_ref().map(ToString::to_string)) {
            *labels_after.entry(l).or_default() += 1;
        }
    }
    if let Some((l, _)) = labels_after.iter().find(|(_, n)| **n > 1)
        && clash.is_none()
        && r.connection_points.is_empty()
    {
        clash = Some(format!("Two of the device's points would both be labelled {l}."));
    }
    if old.graphics != new.graphics {
        changes.push("graphics change".into());
    }
    if old.texts != new.texts {
        changes.push("text slots move".into());
    }
    match (old.defaults.has_polarity, new.defaults.has_polarity) {
        (false, true) => changes.push("has a polarity".into()),
        (true, false) => changes.push("has no polarity".into()),
        (true, true) | (false, false) => {}
    }
    let builtin = !symbols::project::is_project_symbol(old);
    Some(Row {
        rep: rid,
        item,
        page: r.page,
        component: Some(c),
        tag: crate::devices::tags::tag_words(doc, c),
        from: old_id,
        changes,
        clash,
        builtin,
    })
}

/// The row of reference arrow `a`: its points are always the same two, so only its look changes.
#[allow(clippy::too_many_arguments)]
fn arrow_row(
    doc: &Document, item: ItemId, rep: RepresentationId, page: PageId, a: ecad_model::AidId, from: DefinitionId, old: &Definition, new: &Definition,
) -> Row {
    let mut changes = Vec::new();
    if old.graphics != new.graphics {
        changes.push("graphics change".into());
    }
    if old.texts != new.texts {
        changes.push("text slots move".into());
    }
    let clash = crate::continuations::check_arrow_definition(new).err().map(|e| e.to_string());
    let tag = crate::continuations::display_name(doc, a);
    Row { rep, item, page, component: None, tag, from, changes, clash, builtin: !symbols::project::is_project_symbol(old) }
}

/// Every placed copy of `defs` and what moving it to `new` would do.
pub fn impact(doc: &Document, defs: &[DefinitionId], new: &Definition) -> Vec<Row> {
    copies_of(doc, defs)
        .into_iter()
        .filter_map(|(item, rid, _)| {
            let ItemKind::Symbol(s) = &doc.items().get(&item)?.kind else { return None };
            let old = doc.definitions().get(&s.definition)?;
            row(doc, item, rid, s.definition, old, new, None)
        })
        .collect()
}

/// The ops drawing each symbol of `reps`, now of the definition beside it, with definition `new_id` (`new`) where it stands.
///
/// # Errors
/// As [`update_ops`].
pub(crate) fn drawn_with(
    doc: &Document, ids: &mut IdAllocator, reps: &[(DefinitionId, RepresentationId)], new_id: DefinitionId, new: &Definition,
) -> Result<Vec<Op>, CmdError> {
    let one = |(from, rep): &(DefinitionId, RepresentationId)| {
        let item = *doc.representations().get(rep)?.items.first()?;
        row(doc, item, *rep, *from, doc.definitions().get(from)?, new, None)
    };
    let rows: Vec<Row> = reps.iter().filter_map(one).collect();
    update_ops(doc, ids, &rows.iter().collect::<Vec<_>>(), new_id, new)
}

/// The ops moving the copies of `rows` to definition `new_id` (`new`). The
/// component's own definition follows when it was the copy's old version.
pub(crate) fn update_ops(doc: &Document, ids: &mut IdAllocator, rows: &[&Row], new_id: DefinitionId, new: &Definition) -> Result<Vec<Op>, CmdError> {
    moved_to(doc, ids, rows, new_id, new, None)
}

/// [`update_ops`], of copies that are to draw `draws` from now on.
pub(super) fn moved_to(
    doc: &Document, ids: &mut IdAllocator, rows: &[&Row], new_id: DefinitionId, new: &Definition, draws: Option<&Draws>,
) -> Result<Vec<Op>, CmdError> {
    const GONE: &str = "A copy is gone.";
    if let Some(why) = symbols::panel_side::not_on_a_page(new).filter(|_| !rows.is_empty()) {
        return Err(CmdError::refused(format!(
            "{why} {} placed: save it as a new symbol.",
            match rows.len() {
                1 => "1 copy is".to_string(),
                n => format!("{n} copies are"),
            }
        )));
    }
    let mut ops = Vec::new();
    let mut set_def: BTreeSet<DeviceId> = BTreeSet::new();
    let mut moved_routes = crate::wires::routes::RouteEdits::new(doc);
    // A device drawn twice shows the same point in both copies; it is changed once.
    let mut rewritten: BTreeSet<ConnectionPointId> = BTreeSet::new();
    let mut added: BTreeSet<(DeviceId, PointKey)> = BTreeSet::new();
    for row in rows {
        if let Some(clash) = &row.clash {
            return Err(CmdError::refused(format!(
                "{} (p. {}) would clash: {clash}",
                row.tag,
                crate::references::cables::page_number(doc, row.page)
            )));
        }
        let item = doc.items().get(&row.item).ok_or(CmdError::refused(GONE))?;
        let ItemKind::Symbol(inst) = &item.kind else { continue };
        let old = doc.definitions().get(&inst.definition).ok_or(CmdError::refused("A copy's symbol is gone."))?;
        let r = doc.representations().get(&row.rep).ok_or(CmdError::refused(GONE))?;
        let draws = draws_of(r, new, draws);
        let (old, new) = (&*drawn_at(doc, r, old, None), &*drawn_at(doc, r, new, Some(&draws)));
        let Some(c) = row.component else {
            if let Subject::Aid(a) = r.subject {
                ops.extend(crate::continuations::redrawn(doc, a, row.rep, row.item, new_id, new));
            }
            continue;
        };
        let comp = doc.devices().get(&c).ok_or(CmdError::refused("A copy's device is gone."))?;
        let mut after = item.clone();
        after.kind = ItemKind::Symbol(SymbolInstance { definition: new_id, placement: inst.placement });
        if after != *item {
            ops.push(Op::ModifyItem { id: row.item, before: item.clone(), after });
        }
        // Another copy of the device that is not changed here shows some of its points too: those stay.
        let is_shown_elsewhere = |t: ConnectionPointId| {
            let others = doc.representations_of(Subject::Device(c)).filter(|(id, _)| !rows.iter().any(|r| r.rep == *id));
            others.into_iter().any(|(_, r)| doc.points_of_symbol(r).iter().any(|(x, _)| *x == t))
        };
        if comp.definition == Some(inst.definition) && set_def.insert(c) {
            ops.push(Op::SetDeviceDefinition { id: c, before: comp.definition, after: Some(new_id) });
            ops.extend(crate::devices::retype(c, comp, new_id, &new.device_type));
        }
        let new_keys: BTreeMap<&PointKey, &ConnectionPointDef> = new.connection_points.iter().map(|t| (&t.key, t)).collect();
        let mut cps = r.connection_points.clone();
        for td in &old.connection_points {
            let Some(t) = shown_connection_point(doc, r, old, &td.key) else { continue };
            let term = doc.connection_points().get(&t).ok_or(CmdError::refused("A connection point is gone."))?;
            match new_keys.get(&td.key) {
                None => {
                    // Rows with a wired removal clash, so this one is unwired.
                    if !is_shown_elsewhere(t) && rewritten.insert(t) {
                        ops.push(Op::RemoveConnectionPoint { id: t, connection_point: term.clone() });
                    }
                    cps.remove(&t);
                }
                Some(nd) => {
                    // A label, a number of wires or a side set on the device itself stays; which is + and - is the symbol's.
                    let label = if term.label == td.label && r.connection_points.is_empty() { &nd.label } else { &term.label };
                    let accepts = if term.accepts == td.accepts { nd.accepts } else { term.accepts };
                    let polarity = nd.polarity;
                    let side = |def: &Definition, d: &ConnectionPointDef| {
                        crate::symbols::starts_on(
                            Some(&comp.device_type),
                            def,
                            d,
                            &d.label.as_ref().map_or_else(|| d.key.to_string(), ToString::to_string),
                        )
                    };
                    let role = if nd.role != td.role && term.role == side(old, td) { side(new, nd) } else { term.role };
                    let was_earth = crate::symbols::seeds_pe(old, &td.key);
                    let protective_earth =
                        if term.protective_earth == was_earth { crate::symbols::seeds_pe(new, &nd.key) } else { term.protective_earth };
                    let after = ConnectionPoint { label: label.clone(), accepts, polarity, role, protective_earth, ..term.clone() };
                    if after != *term && rewritten.insert(t) {
                        ops.push(Op::RemoveConnectionPoint { id: t, connection_point: term.clone() });
                        ops.push(Op::AddConnectionPoint { id: t, connection_point: after });
                    }
                    if !nd.at.near(td.at, TOL) {
                        if cps.contains_key(&t) {
                            cps.insert(t, nd.at);
                        }
                        let (from, to) = (inst.placement.apply(td.at), inst.placement.apply(nd.at));
                        follow(doc, t, r.page, from, to, &mut moved_routes);
                    }
                }
            }
        }
        for nd in new.connection_points.iter().filter(|nd| !old.connection_points.iter().any(|td| td.key == nd.key)) {
            // A copy that lists no points of its own shows the device's by their keys: one that another copy has is there.
            let has_it = |(_, x): (ConnectionPointId, &ConnectionPoint)| x.key.as_ref() == Some(&nd.key);
            if r.connection_points.is_empty() && (added.contains(&(c, nd.key.clone())) || doc.connection_points_of(c).any(has_it)) {
                continue;
            }
            added.insert((c, nd.key.clone()));
            let t: ConnectionPointId = ids.fresh();
            // A clamp or a connector side keeps its key, and is on the position its copy's others are on.
            let beside = nd.key.as_def().is_none().then(|| {
                r.connection_points
                    .keys()
                    .filter_map(|x| doc.connection_points().get(x))
                    .find(|x| x.key.as_ref().is_some_and(|k| k.as_def().is_none()))
            });
            let key = match (&beside, &nd.label) {
                (None, Some(l)) if !r.connection_points.is_empty() => PointKey::Def(l.to_string()),
                _ => nd.key.clone(),
            };
            let label = beside.flatten().map_or_else(|| nd.label.clone(), |x| x.label.clone());
            ops.push(Op::AddConnectionPoint {
                id: t,
                connection_point: ConnectionPoint {
                    owner: c.into(),
                    label,
                    key: Some(key),
                    accepts: nd.accepts,
                    polarity: nd.polarity,
                    protective_earth: crate::symbols::seeds_pe(new, &nd.key),
                    not_used: false,
                    heading: None,
                    seat: None,
                    test_pulse: None,
                    role: crate::symbols::starts_on(
                        doc.devices().get(&c).map(|d| &d.device_type),
                        new,
                        nd,
                        &nd.label.as_ref().map_or_else(|| nd.key.to_string(), ToString::to_string),
                    ),
                },
            });
            if !r.connection_points.is_empty() {
                cps.insert(t, nd.at);
            }
        }
        // The copy's part follows its new definition.
        let role = ecad_model::Role::Part(new.part_role);
        if cps != r.connection_points || role != r.role || draws != r.draws {
            ops.push(Op::ModifyRepresentation {
                id: row.rep,
                before: r.clone(),
                after: Representation { connection_points: cps, role, draws, ..r.clone() },
            });
        }
    }
    ops.extend(moved_routes.ops());
    Ok(ops)
}

/// Move the ends of the routes on `page` landing on connection point `t` at `from` to `to` (the
/// routes' other points stay), gathering several moves of one route in `edits`.
pub(crate) fn follow(doc: &Document, t: ConnectionPointId, page: PageId, from: Pt, to: Pt, edits: &mut crate::wires::routes::RouteEdits<'_>) {
    for r in doc.routes_at(t).filter(|r| doc.routes().get(r).is_some_and(|x| x.page == page)).collect::<Vec<_>>() {
        let Some(route) = edits.get(r) else { continue };
        let n = route.points.len();
        for (i, e) in [(0, route.ends[0]), (n.saturating_sub(1), route.ends[1])] {
            if e == ecad_model::RouteEnd::Point(t)
                && let Some(p) = route.points.get_mut(i)
                && p.near(from, 1e-6)
            {
                *p = to;
            }
        }
    }
}

/// Superseded project versions of `lineage` nothing places once `ops` are applied, as
/// removals; never `keep`.
fn superseded(doc: &Document, lineage: DefinitionId, keep: DefinitionId, ops: &[Op]) -> Vec<Op> {
    let mut leaving: BTreeMap<DefinitionId, usize> = BTreeMap::new();
    let mut comps_leaving: BTreeMap<DefinitionId, usize> = BTreeMap::new();
    for op in ops {
        if let Op::ModifyItem { before: Item { kind: ItemKind::Symbol(a), .. }, after: Item { kind: ItemKind::Symbol(b), .. }, .. } = op
            && a.definition != b.definition
        {
            *leaving.entry(a.definition).or_default() += 1;
        } else if let Op::SetDeviceDefinition { before: Some(d), .. } = op {
            *comps_leaving.entry(*d).or_default() += 1;
        }
    }
    symbols::project::versions_of(doc, lineage)
        .into_iter()
        .filter(|v| v.id != keep)
        .filter(|v| doc.items_using(v.id).len() <= leaving.get(&v.id).copied().unwrap_or(0))
        .filter(|v| doc.components_using(v.id).len() <= comps_leaving.get(&v.id).copied().unwrap_or(0))
        .map(|v| Op::RemoveDefinition { id: v.id, definition: v.def.clone() })
        .collect()
}

// ---------------------------------------------------------------- the commands

/// What a symbol command records and reports.
#[derive(Debug, Clone, PartialEq)]
pub struct SymbolPlan {
    pub ops: Vec<Op>,
    /// The transaction's label.
    pub label: String,
    /// The version saved, or updated to.
    pub id: DefinitionId,
    /// Copies updated.
    pub updated: usize,
    /// Copies left on their version.
    pub left: usize,
}

/// `symbolnew`: version 1 of a new project symbol, copied from definition `from` (a symbol of
/// the project, or a built-in it need not have placed) when given, so the copy is the same kind of thing.
///
/// # Errors
/// The first rule the content breaks, or a `from` that names no definition.
pub(crate) fn plan_new(doc: &Document, ids: &mut IdAllocator, content: &Content, from: Option<DefinitionId>) -> Result<SymbolPlan, CmdError> {
    refuse_problems(content, &Rules { doc, lineage: None, grid: true })?;
    let comes = match from {
        None => Comes::default(),
        Some(f) => match doc.definitions().get(&f) {
            // A project's symbol passes on the built-in it was drawn from.
            Some(d) if symbols::project::is_project_symbol(d) => Comes::of(d, source_of(d)),
            Some(d) => Comes::of(d, d.origin.clone()),
            None => {
                let s = symbols::catalogue::STARTERS
                    .iter()
                    .find(|s| s.id == f)
                    .ok_or(CmdError::not_found("definition", "No such definition to copy from."))?;
                let d = s.iso_definition()?;
                Comes::of(d, d.origin.clone())
            }
        },
    };
    let (id, lineage): (DefinitionId, DefinitionId) = (ids.fresh(), ids.fresh());
    let def = version_definition(content, lineage, 1, &comes)?;
    Ok(SymbolPlan { ops: vec![Op::EmbedDefinition { id, definition: def }], label: format!("New symbol {}", content.name), id, updated: 0, left: 0 })
}

/// Where a change of the project's symbol `d` says that it came from: where `d` did, or the library `d` was taken from as it is.
fn source_of(d: &Definition) -> Option<Origin> {
    d.derived_from.clone().or_else(|| d.origin.clone().filter(|o| o.library != PROJECT_SYMBOLS))
}

/// What `symboledit` and `symbolimpact` are asked to save.
struct Edit {
    lineage: DefinitionId,
    seq: u64,
    /// What the edited symbol says of the new version.
    comes: Comes,
    /// The definitions whose copies are rows: every version of the lineage, or the built-in.
    defs: Vec<DefinitionId>,
    builtin: bool,
}

fn edit_of(doc: &Document, ids: &mut IdAllocator, edited: DefinitionId, new_lineage: bool) -> Result<Edit, CmdError> {
    let d = doc.definitions().get(&edited).ok_or(CmdError::NotFound(Noun::Symbol))?;
    match Version::of(edited, d) {
        Some(v) if !new_lineage => {
            let newest = symbols::project::newest(doc, v.lineage).ok_or(CmdError::NotFound(Noun::Symbol))?;
            let defs = symbols::project::versions_of(doc, v.lineage).iter().map(|x| x.id).collect();
            Ok(Edit {
                lineage: v.lineage,
                seq: newest.seq.saturating_add(1),
                comes: Comes::of(newest.def, source_of(newest.def)),
                defs,
                builtin: false,
            })
        }
        Some(v) => Ok(Edit { lineage: ids.fresh(), seq: 1, comes: Comes::of(v.def, source_of(v.def)), defs: Vec::new(), builtin: false }),
        None => {
            // A built-in (or any other library's) symbol: a project copy that remembers its source.
            let lineage = ids.fresh();
            Ok(Edit {
                lineage,
                seq: 1,
                comes: Comes::of(d, d.origin.clone()),
                defs: if new_lineage { Vec::new() } else { vec![edited] },
                builtin: true,
            })
        }
    }
}

/// What `symbolimpact` reports.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Impact {
    /// The version the save would make.
    pub version: u64,
    /// The edited symbol is a built-in.
    pub builtin: bool,
    /// The copies shown, with what the update does to each.
    pub rows: Vec<Row>,
    /// Every rule the content breaks.
    pub problems: Vec<Problem>,
}

/// `symbolimpact` (read only): every placed copy of the symbol edited from
/// version `edited`, with what saving `content` changes there and whether it clashes; built-ins'
/// copies only with `builtins`.
///
/// # Errors
/// `edited` names no symbol.
pub(crate) fn plan_impact(doc: &Document, ids: &IdAllocator, edited: DefinitionId, content: &Content, builtins: bool) -> Result<Impact, CmdError> {
    let mut ids = ids.clone();
    let e = edit_of(doc, &mut ids, edited, false)?;
    let new = version_definition(content, e.lineage, e.seq, &e.comes)?;
    let rows: Vec<Row> = impact(doc, &e.defs, &new).into_iter().filter(|r| !r.builtin || builtins || e.builtin).collect();
    let whole = symbols::smart::drawn_after(content, &e.comes.behaviour);
    let problems = problems(&whole, &Rules { doc, lineage: (!e.builtin).then_some(e.lineage), grid: true });
    Ok(Impact { version: e.seq, builtin: e.builtin, rows, problems })
}

/// Which placed copies a `symboledit` updates.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Update {
    /// Every copy (refused when one would clash).
    All,
    /// The copies named.
    Selected,
    /// None: the new version is only embedded.
    None,
    /// None, and the save starts a new symbol (version 1 of a new lineage).
    New,
}

impl Update {
    /// The choice given (absent: all).
    pub fn or_all(update: Option<Update>) -> Update {
        update.unwrap_or(Update::All)
    }
}

impl ecad_model::Word for Update {
    const ALL: &'static [Update] = &[Update::All, Update::Selected, Update::None, Update::New];
    const WORDS: &'static [&'static str] = &["all", "selected", "none", "new"];

    fn word(self) -> &'static str {
        match self {
            Update::All => "all",
            Update::Selected => "selected",
            Update::None => "none",
            Update::New => "new",
        }
    }

    fn parse(text: &str) -> Option<Update> {
        Self::ALL.iter().copied().find(|u| u.word() == text)
    }
}

/// An update choice as a call names it (any case).
impl crate::commands::input::Words for Update {
    const WORDS: &'static [&'static str] = &["all", "selected", "none", "new"];

    fn read(text: &str) -> Option<Update> {
        match text.trim().to_ascii_lowercase().as_str() {
            "all" => Some(Update::All),
            "selected" => Some(Update::Selected),
            "none" => Some(Update::None),
            "new" => Some(Update::New),
            _ => None,
        }
    }
}

/// `symboledit`: a new version of the symbol edited from version `edited`, and
/// the chosen placed copies updated, in one transaction; earlier versions nothing places go.
///
/// # Errors
/// No such symbol, a rule the content breaks, nothing changed, a copy that would clash, or a
/// named copy that is not of this symbol.
pub(crate) fn plan_edit(
    doc: &Document, ids: &mut IdAllocator, edited: DefinitionId, content: &Content, update: Update, copies: Option<Vec<RepresentationId>>,
    builtins: bool,
) -> Result<SymbolPlan, CmdError> {
    let new_lineage = update == Update::New;
    let e = edit_of(doc, ids, edited, new_lineage)?;
    let content = &symbols::smart::drawn_after(content, &e.comes.behaviour);
    refuse_problems(content, &Rules { doc, lineage: (!new_lineage && !e.builtin).then_some(e.lineage), grid: true })?;
    let def = version_definition(content, e.lineage, e.seq, &e.comes)?;
    planned(doc, ids, &e, def, update, copies, builtins)
}

/// The symbol whose version `edited` is, with `change` made to what it says of its devices: a new version of its newest one, and every
/// placed copy updated, in one step. Its drawing and its points stay, so nothing that is drawn moves.
///
/// # Errors
/// No such symbol, one of the program's own, nothing changed, or something the symbol cannot say.
pub fn plan_says(doc: &Document, ids: &mut IdAllocator, edited: DefinitionId, change: impl FnOnce(&mut Definition)) -> Result<SymbolPlan, CmdError> {
    let given = doc.definitions().get(&edited).ok_or(CmdError::NotFound(Noun::Symbol))?;
    if symbols::catalogue::built_in(given).is_some() {
        return Err(CmdError::refused(format!("{} is a built-in symbol: it says itself what it does.", given.name)));
    }
    let e = edit_of(doc, ids, edited, false)?;
    let mut def = symbols::project::newest(doc, e.lineage).map_or(given, |n| n.def).clone();
    if e.builtin {
        def.derived_from = def.origin.clone();
    }
    let before = def.clone();
    change(&mut def);
    def.draw_itself();
    symbols::smart::keeps_contacts(&before, &def)?;
    let def = stamped(def, e.lineage, e.seq)?;
    planned(doc, ids, &e, def, Update::All, None, true)
}

/// The new version `def` embedded, and the placed copies that `update` names updated.
fn planned(
    doc: &Document, ids: &mut IdAllocator, e: &Edit, def: Definition, update: Update, copies: Option<Vec<RepresentationId>>, builtins: bool,
) -> Result<SymbolPlan, CmdError> {
    let new_lineage = update == Update::New;
    if !e.builtin
        && !new_lineage
        && let Some(n) = symbols::project::newest(doc, e.lineage)
        && n.def.origin.as_ref().map(|o| o.content_hash) == def.origin.as_ref().map(|o| o.content_hash)
    {
        return Err(CmdError::refused("Nothing changed."));
    }
    let id: DefinitionId = ids.fresh();
    let mut ops = vec![Op::EmbedDefinition { id, definition: def.clone() }];
    let rows = impact(doc, &e.defs, &def);
    let chosen: Vec<&Row> = match update {
        Update::All => {
            let take: Vec<&Row> = rows.iter().filter(|_| !e.builtin || builtins).collect();
            let clashing: Vec<&&Row> = take.iter().filter(|r| r.clash.is_some()).collect();
            if !clashing.is_empty() {
                let names: Vec<String> =
                    clashing.iter().take(8).map(|r| format!("{} (p. {})", r.tag, crate::references::cables::page_number(doc, r.page))).collect();
                return Err(CmdError::refused(format!(
                    "{} placed {} would clash: {}. Use update \"selected\" or move their wires.",
                    clashing.len(),
                    if clashing.len() == 1 { "copy" } else { "copies" },
                    names.join(", ")
                )));
            }
            take
        }
        Update::Selected => {
            let want: BTreeSet<RepresentationId> = copies.unwrap_or_default().into_iter().collect();
            if let Some(r) = want.iter().find(|r| !rows.iter().any(|x| x.rep == **r)) {
                return Err(CmdError::refused(format!("{} is not a placed copy of this symbol.", r.hex())));
            }
            rows.iter().filter(|r| want.contains(&r.rep)).collect()
        }
        Update::None | Update::New => Vec::new(),
    };
    let upd = update_ops(doc, ids, &chosen, id, &def)?;
    ops.extend(upd);
    if !e.builtin && !new_lineage {
        // The new version is embedded in this transaction; earlier versions nothing places go.
        let gone = superseded(doc, e.lineage, id, &ops);
        ops.extend(gone);
    }
    ops.extend(symbols::project::overrides_follow(doc, &ops));
    let (updated, left) = (chosen.len(), rows.len().saturating_sub(chosen.len()));
    Ok(SymbolPlan { ops, label: format!("Edit symbol {}", def.name), id, updated, left })
}

/// `symbolupdate`: the named `copies` (or every copy of `lineage`) moved to version `to` (default:
/// the newest).
///
/// # Errors
/// Neither copies nor a lineage named, a copy that is not of a project symbol, a `to` that is not
/// a version of it, nothing to update, or a copy that would clash.
pub(crate) fn plan_update(
    doc: &Document, ids: &mut IdAllocator, copies: Option<Vec<RepresentationId>>, lineage: Option<DefinitionId>, to: Option<DefinitionId>,
) -> Result<SymbolPlan, CmdError> {
    // The lineage: given, or the first named copy's.
    let lin = match (lineage, &copies) {
        (Some(l), _) => l,
        (None, Some(c)) => {
            let r = c.first().and_then(|r| doc.representations().get(r)).ok_or(CmdError::refused("Name a placed copy or a lineage."))?;
            let (d, _) = crate::devices::tags::rep_definition(doc, r).ok_or(CmdError::refused("That is not a placed symbol."))?;
            symbols::project::own_origin(d).map(|o| o.definition).ok_or(CmdError::refused("That copy is not of a project symbol."))?
        }
        (None, None) => return Err(CmdError::refused("Name the `copies` or the `lineage` to update.")),
    };
    let versions = symbols::project::versions_of(doc, lin);
    let target = match to {
        Some(t) => *versions.iter().find(|v| v.id == t).ok_or(CmdError::refused("`to` is not a version of that symbol."))?,
        None => *versions.last().ok_or(CmdError::NotFound(Noun::Symbol))?,
    };
    let others: Vec<DefinitionId> = versions.iter().map(|v| v.id).filter(|d| *d != target.id).collect();
    let rows = impact(doc, &others, target.def);
    let chosen: Vec<&Row> = match &copies {
        Some(c) => {
            let want: BTreeSet<&RepresentationId> = c.iter().collect();
            if let Some(r) = want.iter().find(|r| !rows.iter().any(|x| x.rep == ***r)) {
                return Err(CmdError::refused(format!("{} does not need an update to this version.", r.hex())));
            }
            rows.iter().filter(|r| want.contains(&r.rep)).collect()
        }
        None => rows.iter().collect(),
    };
    if chosen.is_empty() {
        return Err(CmdError::refused("Nothing to update: every copy shows this version."));
    }
    let mut ops = update_ops(doc, ids, &chosen, target.id, target.def)?;
    let gone = superseded(doc, lin, versions.last().map_or(target.id, |v| v.id), &ops);
    ops.extend(gone.into_iter().filter(|o| !matches!(o, Op::RemoveDefinition { id, .. } if *id == target.id)));
    ops.extend(symbols::project::overrides_follow(doc, &ops));
    Ok(SymbolPlan { ops, label: format!("Update symbol {}", target.def.name), id: target.id, updated: chosen.len(), left: 0 })
}

/// How many of a symbol's users a refused delete names.
const USERS_NAMED: usize = 5;

/// What uses the versions `versions` of a symbol, each with its page: the devices and arrows drawn with it, then the
/// devices that have it and are drawn nowhere.
fn users(doc: &Document, versions: &[Version<'_>]) -> Vec<String> {
    let defs: Vec<DefinitionId> = versions.iter().map(|v| v.id).collect();
    let mut drawn: BTreeSet<DeviceId> = BTreeSet::new();
    let mut out = Vec::new();
    for (_, rep, page) in copies_of(doc, &defs) {
        let name = match doc.representations().get(&rep).map(|r| r.subject) {
            Some(Subject::Device(c)) => {
                drawn.insert(c);
                crate::devices::tags::tag_words(doc, c)
            }
            Some(Subject::Aid(a)) => crate::continuations::display_name(doc, a),
            _ => continue,
        };
        out.push(format!("{name} ({})", crate::references::cables::page_number_words(doc, page)));
    }
    let undrawn: BTreeSet<DeviceId> = defs.iter().flat_map(|d| doc.components_using(*d)).filter(|c| !drawn.contains(c)).collect();
    out.extend(undrawn.into_iter().map(|c| crate::devices::tags::tag_words(doc, c)));
    out
}

/// `symboldelete`: the project symbol `lineage` with all its versions, and the project's own values for it.
///
/// # Errors
/// No such symbol of the project, or one that is used, naming what uses it.
pub(crate) fn plan_delete(doc: &Document, lineage: DefinitionId) -> Result<SymbolPlan, CmdError> {
    let versions = symbols::project::versions_of(doc, lineage);
    let newest = versions.last().ok_or(CmdError::NotFound(Noun::Symbol))?;
    let name = &newest.def.name;
    let users = users(doc, &versions);
    if !users.is_empty() {
        let more = users.len().saturating_sub(USERS_NAMED);
        let named = users.iter().take(USERS_NAMED).map(String::as_str).collect::<Vec<_>>().join(", ");
        let more = if more > 0 { format!(" and {more} more") } else { String::new() };
        return Err(CmdError::refused(format!("{name} is used by {named}{more}. Delete a symbol when nothing uses it.")));
    }
    let mut ops: Vec<Op> = versions.iter().map(|v| Op::RemoveDefinition { id: v.id, definition: v.def.clone() }).collect();
    ops.extend(symbols::project::overrides_follow(doc, &ops));
    Ok(SymbolPlan { ops, label: format!("Delete symbol {name}"), id: newest.id, updated: 0, left: 0 })
}

// ---------------------------------------------------------------- make symbol

/// The point of the page a made symbol's (0, 0) goes to: the bounding-box centre of `prims` on
/// the nearest point of the grid symbols stand on, `step` apart ([`symbol_step`](symbols::symbol_step)).
pub fn grid_origin(prims: &[Primitive], step: f64) -> Pt {
    let mut pts: Vec<Pt> = Vec::new();
    for p in prims {
        match p {
            Primitive::Line { a, b } => pts.extend([*a, *b]),
            Primitive::Polyline { vertices, .. } => pts.extend(vertices.iter().copied()),
            Primitive::Arc { center, radius, .. } | Primitive::Circle { center, radius } => {
                pts.extend([Pt::new(center.x - radius, center.y - radius), Pt::new(center.x + radius, center.y + radius)])
            }
            Primitive::Text { at, .. } | Primitive::Point { at } => pts.push(*at),
        }
    }
    let pts: Vec<Pt> = pts.into_iter().filter(|p| p.is_finite()).collect();
    let Some(first) = pts.first().copied() else { return Pt::new(0.0, 0.0) };
    let (mut lo, mut hi) = (first, first);
    for p in &pts {
        lo = Pt::new(lo.x.min(p.x), lo.y.min(p.y));
        hi = Pt::new(hi.x.max(p.x), hi.y.max(p.y));
    }
    let snap = |x: f64| (x / step).round() * step;
    Pt::new(snap((lo.x + hi.x) / 2.0), snap((lo.y + hi.y) / 2.0))
}

/// The refusal for item `i` of a selection that has a meaning, naming its
/// object: `Wire 24V-05 is not plain geometry; Make symbol takes lines, arcs and text.`
pub fn not_plain(doc: &Document, i: ItemId) -> String {
    let what = match doc.representation_of_item(i).map(|(_, r)| r.subject) {
        Some(Subject::Wire(c)) => format!("Wire {}", crate::wires::words::wire_words(doc, c)),
        Some(Subject::Device(c)) => crate::devices::tags::tag_words(doc, c),
        Some(Subject::Cable(k)) => crate::references::cables::cable_words(doc, k),
        // A line names the wire it carries; a loose line carries none.
        Some(Subject::Route(r)) => match crate::wires::routes::wire_of_route(doc, r) {
            Some(c) => format!("Wire {}", crate::wires::words::wire_words(doc, c)),
            None => "A line".to_string(),
        },
        Some(Subject::Aid(a)) => match doc.aids().get(&a).map(ecad_model::Aid::kind) {
            Some(ecad_model::AidKind::Box) => "A location box".to_string(),
            Some(ecad_model::AidKind::Outline) => "A device's outline".to_string(),
            Some(ecad_model::AidKind::Cloud) => "A revision cloud".to_string(),
            Some(ecad_model::AidKind::Overview) => "A node's overview".to_string(),
            Some(ecad_model::AidKind::SingleLine) => "What is drawn on a single-line page".to_string(),
            Some(ecad_model::AidKind::Continuation) | None => "A reference arrow".to_string(),
        },
        None => "Part of the selection".to_string(),
    };
    format!("{what} is not plain geometry; Make symbol takes lines, arcs and text.")
}

/// What `makesymbol` of plain geometry records: the symbol, and the device placed in place of the
/// drawing (component, representation, tag) when it replaces it.
#[derive(Debug, Clone, PartialEq)]
pub struct Made {
    pub plan: SymbolPlan,
    pub placed: Option<(DeviceId, RepresentationId, String)>,
}

/// Where a made symbol goes.
pub struct MakeAt {
    /// The page of the selection.
    pub page: PageId,
    /// The style of the placed copy.
    pub style: Style,
    /// The page point of the symbol's origin (default: [`grid_origin`] of the drawing).
    pub at: Option<Pt>,
    /// Replace the drawing on the page with the new symbol.
    pub replace: bool,
}

/// `makesymbol` of plain geometry: a symbol of the selection's `items` (lines,
/// arcs and text with no meaning). Without `content.graphics` the page geometry is taken as it is
/// and points and slots are page points; with it (the builder's drawing, in the symbol's frame)
/// they are in that frame.
///
/// # Errors
/// An empty selection, an item that is not a plain shape, a rule the content breaks, or no tag
/// left for the placed device.
pub fn plan_make(
    ledger: &Ledger, ids: &mut IdAllocator, tag_high: &mut TagHigh, items: &[ItemId], mut content: Content, at: MakeAt,
) -> Result<Made, CmdError> {
    let doc = ledger.document();
    if items.is_empty() {
        return Err(CmdError::refused("Select the lines, arcs and texts to make a symbol of."));
    }
    let mut prims = Vec::new();
    for i in items {
        match doc.items().get(i).map(|x| &x.kind) {
            Some(ItemKind::Primitive(pr)) => prims.push(pr.clone()),
            _ => return Err(CmdError::refused("Make symbol takes lines, arcs and text.")),
        }
    }
    let origin = at.at.unwrap_or_else(|| grid_origin(&prims, symbols::symbol_step(doc)));
    let frame = Placement { origin, scale: symbols::drawn_scale(doc), ..Placement::default() };
    if content.graphics.is_empty() {
        content.graphics = prims.iter().map(|x| in_frame(x, &frame).into()).collect();
        for pt in &mut content.points {
            pt.at = frame.local(pt.at);
        }
        for sl in &mut content.slots {
            sl.at = frame.local(sl.at);
        }
    }
    refuse_problems(&content, &Rules { doc, lineage: None, grid: true })?;
    let (id, lineage): (DefinitionId, DefinitionId) = (ids.fresh(), ids.fresh());
    let def = version_definition(&content, lineage, 1, &Comes::default())?;
    let mut ops = vec![Op::EmbedDefinition { id, definition: def.clone() }];
    let mut placed = None;
    if at.replace {
        for i in items {
            if let Some(it) = doc.items().get(i) {
                ops.push(Op::RemoveItem { id: *i, item: it.clone() });
            }
        }
        let pl = Placement { origin, rotation: Radians(0.0), mirror: false, scale: symbols::drawn_scale(doc) };
        let plan = plan_place(ledger, ids, tag_high, at.page, at.style, id, &def, pl, None, None)?;
        placed = Some((plan.component, plan.representation, plan.tag.clone()));
        ops.extend(plan.ops);
    }
    Ok(Made { plan: SymbolPlan { ops, label: format!("Make symbol {}", content.name), id, updated: 0, left: 0 }, placed })
}

/// What promoting a drawn component records, and its new symbol representation.
#[derive(Debug, Clone, PartialEq)]
pub struct Promoted {
    pub plan: SymbolPlan,
    pub representation: RepresentationId,
}

/// Promote drawn component `c`: its drawn representation becomes a
/// symbol representation of the same component, keeping component, terminal and wire IDs. The
/// placed symbol takes the drawing's style, else `fallback`.
///
/// # Errors
/// No such device, one that has symbols or no drawing, a drawing that holds more than plain
/// shapes, or a rule the content breaks.
pub fn plan_promote(doc: &Document, ids: &mut IdAllocator, c: DeviceId, mut content: Content, fallback: Style) -> Result<Promoted, CmdError> {
    let comp = doc.devices().get(&c).ok_or(CmdError::NotFound(Noun::Device))?.clone();
    let symbols_of: Vec<(RepresentationId, &Representation)> = doc.representations_of(Subject::Device(c)).collect();
    if symbols_of.iter().any(|(_, r)| r.form == Form::Symbol) || comp.definition.is_some() {
        return Err(CmdError::refused("Only a drawn component with no symbols can be made into a symbol."));
    }
    let (rid, rep) = symbols_of
        .iter()
        .find(|(_, r)| r.form == Form::Drawn)
        .map(|(i, r)| (*i, (*r).clone()))
        .ok_or(CmdError::refused("That device has no drawing to make a symbol of."))?;
    let mut prims = Vec::new();
    for i in &rep.items {
        match doc.items().get(i).map(|x| &x.kind) {
            Some(ItemKind::Primitive(pr)) => prims.push(pr.clone()),
            _ => return Err(CmdError::refused("The drawing holds something that is not a plain shape.")),
        }
    }
    let origin = grid_origin(&prims, symbols::symbol_step(doc));
    let frame = Placement { origin, scale: symbols::drawn_scale(doc), ..Placement::default() };
    content.graphics = prims.iter().map(|x| in_frame(x, &frame).into()).collect();
    // Points: the drawing's connection points, keyed by terminal key, else label, else 1…n.
    let mut points = Vec::new();
    let mut rekey: Vec<(ConnectionPointId, PointKey)> = Vec::new();
    let mut used = BTreeSet::new();
    for (n, (t, at)) in rep.connection_points.iter().enumerate() {
        let term = doc.connection_points().get(t).ok_or(CmdError::refused("A connection point is gone."))?;
        let mut key = term
            .key
            .clone()
            .or_else(|| term.label.as_ref().map(|l| PointKey::Def(l.to_string())))
            .unwrap_or_else(|| PointKey::Def((n + 1).to_string()));
        if !used.insert(key.clone()) {
            key = PointKey::Def(format!("{}", n + 1));
            used.insert(key.clone());
        }
        if term.key.as_ref() != Some(&key) {
            rekey.push((*t, key.clone()));
        }
        points.push(ConnectionPointDef {
            earth: crate::symbols::said_earth(&key, term.protective_earth),
            key,
            label: term.label.clone(),
            at: frame.local(*at),
            accepts: term.accepts,
            polarity: term.polarity,
            role: term.role,
        });
    }
    content.points = points;
    for sl in &mut content.slots {
        sl.at = frame.local(sl.at);
    }
    // The symbol made from the device's drawing declares the type the device has.
    content.device_type = comp.device_type.clone();
    refuse_problems(&content, &Rules { doc, lineage: None, grid: false })?;
    let (id, lineage, item, new_rep): (DefinitionId, DefinitionId, ItemId, RepresentationId) = (ids.fresh(), ids.fresh(), ids.fresh(), ids.fresh());
    let def = version_definition(&content, lineage, 1, &Comes::default())?;
    if let Some(why) = symbols::panel_side::not_on_a_page(&def) {
        return Err(CmdError::refused(why));
    }
    let style = rep.items.first().and_then(|i| doc.items().get(i)).map_or(fallback, |i| i.style.clone());
    let part = def.part_role;
    let mut ops = vec![Op::EmbedDefinition { id, definition: def }, Op::UnlinkRepresentation { id: rid, rep: rep.clone() }];
    for i in &rep.items {
        if let Some(it) = doc.items().get(i) {
            ops.push(Op::RemoveItem { id: *i, item: it.clone() });
        }
    }
    ops.push(Op::AddItem {
        id: item,
        item: Item::new(
            rep.page,
            style,
            ItemKind::Symbol(SymbolInstance {
                definition: id,
                placement: Placement { origin, rotation: Radians(0.0), mirror: false, scale: symbols::drawn_scale(doc) },
            }),
        ),
    });
    ops.push(Op::LinkRepresentation {
        id: new_rep,
        rep: Representation {
            texts: Default::default(),
            description: None,
            subject: Subject::Device(c),
            page: rep.page,
            form: Form::Symbol,
            role: ecad_model::Role::Part(part),
            items: vec![item],
            connection_points: BTreeMap::new(),
            locked: false,
            draws: Default::default(),
        },
    });
    ops.push(Op::SetDeviceDefinition { id: c, before: comp.definition, after: Some(id) });
    for (t, key) in rekey {
        if let Some(term) = doc.connection_points().get(&t) {
            ops.push(Op::RemoveConnectionPoint { id: t, connection_point: term.clone() });
            ops.push(Op::AddConnectionPoint { id: t, connection_point: ConnectionPoint { key: Some(key), ..term.clone() } });
        }
    }
    Ok(Promoted { plan: SymbolPlan { ops, label: format!("Make symbol {}", content.name), id, updated: 0, left: 0 }, representation: new_rep })
}

// ---------------------------------------------------------------- placing

/// A planned placement of a project symbol.
#[derive(Debug, Clone, PartialEq)]
pub struct PlacedProject {
    pub ops: Vec<Op>,
    pub component: DeviceId,
    pub representation: RepresentationId,
    pub tag: String,
    /// Joined as an additional main symbol: the labels of the device's points it shows again.
    pub additional: Option<Vec<String>>,
    /// The symbol's connection points (definition key, label, point), in definition order, as a built-in
    /// symbol's placement gives them.
    pub connection_points: Vec<(PointKey, String, ConnectionPointId)>,
}

/// Plan placing version `def_id` (`def`) at `pl` on `page`: a new device (`join: device`), or a
/// part of device `join` (`join: part`). A new device takes the stored tag `tag` when one was
/// typed (already normalised, and held by no device), else the next free number of its prefix.
/// A free line end lying on one of its new connection points lands on that point.
///
/// # Errors
/// No tag number left; a part with no device, a label the device already has, or a single-line symbol.
#[allow(clippy::too_many_arguments)]
pub fn plan_place(
    ledger: &Ledger, ids: &mut IdAllocator, tag_high: &mut TagHigh, page: PageId, style: Style, def_id: DefinitionId, def: &Definition,
    pl: Placement, join: Option<DeviceId>, tag: Option<ecad_model::naming::tag::Entry>,
) -> Result<PlacedProject, CmdError> {
    if let Some(why) = symbols::panel_side::not_on_a_page(def) {
        return Err(CmdError::refused(why));
    }
    let key = def.defaults.key.as_ref().map(|k| k.to_string()).unwrap_or_default();
    let (item, representation): (ItemId, RepresentationId) = (ids.fresh(), ids.fresh());
    let instance = Item::new(page, style, ItemKind::Symbol(SymbolInstance { definition: def_id, placement: pl }));
    let mut ops = Vec::new();
    let doc = ledger.document();
    match (symbols::project::join_of(def), join) {
        (Join::Part, None) => Err(CmdError::refused(format!("{} is part of a device: name the `device` it joins.", def.name))),
        (_, Some(c)) => {
            if !doc.devices().contains_key(&c) {
                return Err(CmdError::NotFound(Noun::Device));
            }
            // Unlabelled points count by their key.
            let have: BTreeMap<String, ConnectionPointId> =
                doc.connection_points_of(c).map(|(t, _)| (crate::devices::merge::label_of(doc, t), t)).collect();
            // A main symbol joining a device that has its main symbol is an additional one: a label the
            // device has is that same point, shown again.
            let additional = (def.part_role == ecad_model::PartRole::Head || symbols::project::join_of(def) == Join::Device)
                && crate::symbols::reps::main_symbol(doc, c).is_some();
            let first = crate::devices::first_symbol(doc, c, def_id, &def.device_type);
            let device_type = if first.is_some() { Some(&def.device_type) } else { doc.devices().get(&c).map(|d| &d.device_type) };
            ops.extend(first.iter().cloned());
            let mut cps = BTreeMap::new();
            let mut shared = Vec::new();
            let mut placed = Vec::new();
            for td in &def.connection_points {
                let label = td.label.as_ref().map_or_else(|| td.key.to_string(), ToString::to_string);
                if let (true, Some(t)) = (additional, have.get(&label)) {
                    cps.insert(*t, td.at);
                    placed.push((td.key.clone(), label.clone(), *t));
                    shared.push(label);
                    continue;
                }
                if have.contains_key(&label) {
                    return Err(CmdError::refused(format!("{} already has a connection point {label}.", crate::devices::tags::tag_words(doc, c))));
                }
                let t: ConnectionPointId = ids.fresh();
                // A point drawn without a label stays unlabelled: it prints no label (bug 1).
                ops.push(Op::AddConnectionPoint {
                    id: t,
                    connection_point: ConnectionPoint {
                        owner: c.into(),
                        label: td.label.clone(),
                        key: Some(td.label.as_ref().map_or_else(|| td.key.clone(), |l| PointKey::Def(l.to_string()))),
                        accepts: td.accepts,
                        polarity: td.polarity,
                        protective_earth: crate::symbols::seeds_pe(def, &td.key),
                        not_used: false,
                        heading: None,
                        seat: None,
                        test_pulse: None,
                        role: crate::symbols::starts_on(device_type, def, td, &label),
                    },
                });
                cps.insert(t, td.at);
                placed.push((td.key.clone(), label, t));
            }
            ops.push(Op::AddItem { id: item, item: instance });
            ops.push(Op::LinkRepresentation {
                id: representation,
                rep: Representation {
                    texts: Default::default(),
                    description: None,
                    subject: Subject::Device(c),
                    page,
                    form: Form::Symbol,
                    role: ecad_model::Role::Part(if additional { ecad_model::PartRole::Additional } else { def.part_role }),
                    items: vec![item],
                    connection_points: cps.clone(),
                    locked: false,
                    draws: Default::default(),
                },
            });
            // Free line ends lying on its new points land on them.
            ops.extend(crate::wires::placing::land_free_ends(doc, page, &pl, cps.iter().map(|(t, at)| (*at, *t))).0);
            Ok(PlacedProject {
                ops,
                component: c,
                representation,
                tag: crate::devices::tags::tag_words(doc, c),
                additional: additional.then_some(shared),
                connection_points: placed,
            })
        }
        (Join::Device, None) => {
            let prefix = field_value(doc, &key, def, Field::Prefix).unwrap_or_else(|| "X".into());
            let given = tag_high.given(ledger, tag, &prefix)?;
            let tag = given.shown();
            let c: DeviceId = ids.fresh();
            // A project's typed description for the symbol, if any; its name is no description.
            let description = field_value(doc, &key, def, Field::Description);
            // The default rating is read by the group's reader; text it cannot
            // read (ambiguous since it was saved) is kept as the note, never guessed.
            let rating = field_value(doc, &key, def, Field::Rating);
            let (device_type, rating_note) = crate::devices::ratings::rated(&def.device_type, &tag, rating.as_deref())
                .unwrap_or_else(|_| (def.device_type.clone(), rating.as_deref().and_then(|r| ecad_model::objects::devices::RatingNote::new(r).ok())));
            ops.push(Op::CreateDevice {
                id: c,
                device: crate::devices::with_given(
                    Device {
                        description: description.as_deref().and_then(crate::devices::description_of),
                        rating_note,
                        definition: Some(def_id),
                        network_connections: crate::devices::network::starting(doc, &device_type),
                        device_type: device_type.clone(),
                        ..Device::default()
                    },
                    &given,
                )?,
            });
            let mut points = Vec::new();
            let mut placed = Vec::new();
            for td in &def.connection_points {
                let t: ConnectionPointId = ids.fresh();
                ops.push(Op::AddConnectionPoint {
                    id: t,
                    connection_point: ConnectionPoint {
                        owner: c.into(),
                        label: td.label.clone(),
                        key: Some(td.key.clone()),
                        accepts: td.accepts,
                        polarity: td.polarity,
                        protective_earth: crate::symbols::seeds_pe(def, &td.key),
                        not_used: false,
                        heading: None,
                        seat: None,
                        test_pulse: None,
                        role: crate::symbols::starts_on(
                            Some(&device_type),
                            def,
                            td,
                            &td.label.as_ref().map_or_else(|| td.key.to_string(), ToString::to_string),
                        ),
                    },
                });
                points.push((td.at, t));
                placed.push((td.key.clone(), td.label.as_ref().map_or_else(|| td.key.to_string(), ToString::to_string), t));
            }
            ops.push(Op::AddItem { id: item, item: instance });
            ops.push(Op::LinkRepresentation {
                id: representation,
                rep: Representation {
                    texts: Default::default(),
                    description: None,
                    subject: Subject::Device(c),
                    page,
                    form: Form::Symbol,
                    role: ecad_model::Role::Part(def.part_role),
                    items: vec![item],
                    connection_points: BTreeMap::new(),
                    locked: false,
                    draws: Default::default(),
                },
            });
            // Free line ends lying on its new points land on them.
            ops.extend(crate::wires::placing::land_free_ends(doc, page, &pl, points).0);
            Ok(PlacedProject { ops, component: c, representation, tag, additional: None, connection_points: placed })
        }
    }
}

/// `field` for a new placement of `def` (key `key`): the project's override, else the definition's
/// own value (the definition need not be embedded yet: `makesymbol` places it in its own
/// transaction).
fn field_value(doc: &Document, key: &str, def: &Definition, field: Field) -> Option<String> {
    crate::defaults::symbols::project_value(doc, key, field).or_else(|| crate::defaults::symbols::definition_value(def, field))
}

/// One placed copy in a `symbolimpact` reply: where it is and what an update does there.
#[derive(serde::Serialize, serde::Deserialize, schemars::JsonSchema, Debug, Clone, PartialEq, Eq)]
pub struct ImpactRow {
    /// The copy.
    pub rep: RepresentationId,
    /// Its symbol item.
    pub item: ItemId,
    /// Its page.
    pub page: PageId,
    /// The page's number.
    pub page_number: String,
    /// Its place (page and zone), `?` when it cannot be located.
    pub place: String,
    /// Its device (null: a reference arrow).
    pub device: Option<DeviceId>,
    /// The device's tag, or the arrow's name.
    pub tag: String,
    /// The version it shows now.
    pub from: DefinitionId,
    /// What an update changes there, in words.
    pub changes: Vec<String>,
    /// Why the update cannot be made there (null: it can).
    pub clash: Option<String>,
    /// A placed built-in, unticked unless asked for.
    pub builtin: bool,
}

/// Copy `r` as `symbolimpact` lists it.
pub fn impact_row(
    r: &Row, doc: &Document, book: &ecad_model::document::book::Book, places: &mut crate::references::devices::places::Places<'_>,
) -> ImpactRow {
    let at = match doc.items().get(&r.item).map(|i| &i.kind) {
        Some(ecad_model::ItemKind::Symbol(s)) => Some(s.placement.origin),
        _ => None,
    };
    ImpactRow {
        rep: r.rep,
        item: r.item,
        page: r.page,
        page_number: book.number(doc, r.page),
        place: places.text(r.page, at),
        device: r.component,
        tag: r.tag.clone(),
        from: r.from,
        changes: r.changes.clone(),
        clash: r.clash.clone(),
        builtin: r.builtin,
    }
}

/// A symbol version as the builder's commands answer it.
#[derive(serde::Serialize, serde::Deserialize, schemars::JsonSchema, Debug, Clone, PartialEq, Eq)]
pub struct SymbolVersion {
    /// The version written.
    pub definition: DefinitionId,
    /// Its symbol (null: not a project symbol).
    pub lineage: Option<DefinitionId>,
    /// Its version number.
    pub version: Option<u64>,
    /// Its key.
    pub key: Option<String>,
    /// Its name.
    pub name: Option<String>,
}

/// Version `id` as the builder's commands answer it.
pub fn result(doc: &Document, id: DefinitionId) -> SymbolVersion {
    let d = doc.definitions().get(&id);
    let o = d.and_then(|d| d.origin.as_ref());
    SymbolVersion {
        definition: id,
        lineage: o.map(|o| o.definition),
        version: o.map(|o| o.library_seq),
        key: d.and_then(|d| d.defaults.key.as_ref().map(|k| k.as_str().to_string())),
        name: d.map(|d| d.name.as_str().to_string()),
    }
}
