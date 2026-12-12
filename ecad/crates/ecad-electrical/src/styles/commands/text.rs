//! The text commands' rules: the texts of a page (`pagetexts`), a moved tag or connection point
//! label (`movetext`), the text kind a call names, and the scope the defaults list is resolved at
//! (`defaults`). Each function reads the document and returns the ops to commit and what to
//! report; the generic commands are declared at the end, measured with the look the runner gives
//! them. The text style table (`textstyle`) and which texts are shown (`showtext`) are the look's:
//! `ecad_drawing_style::text::commands`.

use ecad_model::Word;
use ecad_model::registry::{Entry, Resolved, Source};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use ecad_model::{ConnectionPointId, DeviceId, Document, Form, Noun, ObjectRef, Op, PageId, Pt, RepresentationId, Subject, TextHAlign, TextVAlign};

use super::defaults::level_word;
use crate::commands::input::Point;
use crate::commands::request::{Reply, Request};
use crate::commands::run::{Access, Cx, Generic, Outcome, Pages};
use crate::defaults::{self};
use crate::devices::text_place;
use crate::devices::texts::TextOf;
use crate::devices::{self};
use crate::error::CmdError;
use ecad_model::look::{Look, TextKind};
use ecad_model::registry::Scope;

/// Refusals.
pub const BAD_HEIGHT: &str = "A text height is 0.5 to 10 mm.";
pub const BAD_POINT: &str = "A text position must be a finite point.";
pub const BAD_JUSTIFY: &str = "Justify is two letters: L, C or R, then T, M or B.";
pub(crate) const NEEDS_CONNECTION_POINT: &str = "point_label needs the connection point's key.";
pub const NOT_A_SYMBOL: &str = "That representation is not a symbol.";

/// Whether a text is shown, as a call says it: its word, a yes/no word, or its panel label.
impl crate::commands::input::Words for ecad_model::look::Shown {
    const WORDS: &'static [&'static str] = <ecad_model::look::Shown as ecad_model::Word>::WORDS;

    fn read(text: &str) -> Option<Self> {
        ecad_model::look::Shown::from_input(text)
    }
}

// ---------------------------------------------------------------- defaults

/// The scope a `defaults` call resolves at: a symbol, else a device and a page, else the project.
///
/// # Errors
/// A representation, component or page the project does not have.
pub fn scope(doc: &Document, rep: Option<RepresentationId>, component: Option<DeviceId>, page: Option<PageId>) -> Result<Scope, CmdError> {
    if let Some(r) = rep {
        if !doc.representations().contains_key(&r) {
            return Err(CmdError::refused(format!("No representation {}.", r.hex())));
        }
        return Ok(Scope::symbol(doc, r));
    }
    let mut at = Scope::project();
    if let Some(c) = component {
        if !doc.devices().contains_key(&c) {
            return Err(CmdError::refused(format!("No component {}.", c.hex())));
        }
        at.component = Some(c);
    }
    if let Some(pg) = page {
        if !doc.pages().contains_key(&pg) {
            return Err(CmdError::refused(format!("No page {}.", pg.hex())));
        }
        at.page = Some(pg);
    }
    Ok(at)
}

/// Whether `key` names a default: a registry entry or a project symbol's field.
///
/// # Errors
/// No default has that key.
pub fn default_key(doc: &Document, registry: &ecad_model::registry::data::Registry, key: &str) -> Result<(), CmdError> {
    if registry.find(key).is_none() && defaults::symbols::family(doc, key).is_none() {
        return Err(CmdError::refused(format!("No default \"{key}\".")));
    }
    Ok(())
}

// ---------------------------------------------------------------- pagetexts

/// The page `pagetexts` lists: the one given, else the one shown.
///
/// # Errors
/// Neither given nor shown, or a page the project does not have.
pub(crate) fn text_page(doc: &Document, page: Option<PageId>, shown: Option<PageId>) -> Result<PageId, CmdError> {
    let page = page.or(shown).ok_or(CmdError::input("`page` (hex id) is required: no page is shown"))?;
    if !doc.pages().contains_key(&page) {
        return Err(CmdError::refused(format!("No page {}.", page.hex())));
    }
    Ok(page)
}

// ---------------------------------------------------------------- movetext

/// The justification a `movetext` call gives (`"RT"`…), read.
///
/// # Errors
/// Not two letters L, C or R, then T, M or B.
pub fn justify(code: Option<&str>) -> Result<Option<(TextHAlign, TextVAlign)>, CmdError> {
    code.map(|c| text_place::parse_justify(c).ok_or(CmdError::refused(BAD_JUSTIFY))).transpose()
}

/// A movable derived text: a symbol's tag block, or one of its connection point labels.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct MoveTarget {
    /// The symbol's device.
    pub component: DeviceId,
    /// The device property its place is stored under.
    pub key: String,
    /// Which text of the symbol it is.
    pub of: TextOf,
    /// The symbol's page.
    pub page: PageId,
}

/// The text of symbol `rep` that `kind` (and `connection_point`, for a label) names.
///
/// # Errors
/// No such representation, not a symbol, no such connection point on it, or a kind that does
/// not move.
pub(crate) fn move_target(
    doc: &Document, rep: RepresentationId, kind: TextKind, connection_point: Option<ConnectionPointId>,
) -> Result<MoveTarget, CmdError> {
    let r = doc.representations().get(&rep).ok_or_else(|| CmdError::refused(format!("No representation {}.", rep.hex())))?;
    let c = match r.subject {
        Subject::Device(c) if r.form == Form::Symbol => c,
        _ => return Err(CmdError::refused(NOT_A_SYMBOL)),
    };
    let (key, of) = match kind {
        TextKind::Tag => (format!("{}tag.at", text_place::symbol_prefix(rep)), TextOf::Tag),
        TextKind::PointLabel => {
            let t = connection_point.ok_or(CmdError::refused(NEEDS_CONNECTION_POINT))?;
            if doc.connection_points().get(&t).is_none_or(|x| x.device() != Some(c)) {
                return Err(CmdError::refused(format!("No connection point {} on that symbol.", t.hex())));
            }
            (devices::texts::point_label_key(doc, rep, t), TextOf::ConnectionPoint(t))
        }
        _ => return Err(CmdError::refused("Only a tag or a connection point label can be moved.")),
    };
    Ok(MoveTarget { component: c, key, of, page: r.page })
}

/// What a `movetext` call records.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct MovePlan {
    /// The op, or `None` when the place is already so.
    pub op: Option<Op>,
    /// "Move tag -K1", "Reset label".
    pub label: String,
    /// The stored place after it (`None`: the computed place).
    pub after: Option<String>,
}

/// Move text `t` of symbol `rep` to page point `to` (`None`: back to its computed place), with
/// `justify`, else the text's current justification `current`, else left top.
///
/// # Errors
/// The symbol cannot be drawn, or `to` has no place in the symbol's frame.
pub(crate) fn plan_move(
    doc: &Document, rep: RepresentationId, kind: TextKind, t: &MoveTarget, to: Option<Pt>, justify: Option<(TextHAlign, TextVAlign)>,
    current: Option<(TextHAlign, TextVAlign)>,
) -> Result<MovePlan, CmdError> {
    let r = doc.representations().get(&rep).ok_or(CmdError::NotFound(Noun::Representation))?;
    let (_, pl) = devices::tags::rep_definition(doc, r).ok_or(CmdError::refused("That symbol cannot be drawn."))?;
    let after = match to {
        None => None,
        Some(to) => {
            let (h, v) = justify.or(current).unwrap_or((TextHAlign::Left, TextVAlign::Top));
            let local = text_place::to_local(&pl, to).ok_or(CmdError::refused(BAD_POINT))?;
            Some(text_place::at_text(local, h, v))
        }
    };
    let c = t.component;
    let before = doc.devices().get(&c).and_then(|x| x.properties.get(&t.key)).cloned();
    let what = match kind {
        TextKind::Tag => format!("tag {}", devices::tags::tag_words(doc, c)),
        _ => "label".to_string(),
    };
    let label = if after.is_some() { format!("Move {what}") } else { format!("Reset {what}") };
    let op = (before != after).then(|| Op::SetProperty { object: ObjectRef::Device(c), key: t.key.clone(), before, after: after.clone() });
    Ok(MovePlan { op, label, after })
}

/// The JSON form of a registry value.
pub fn registry_value(r: &Resolved<'_>) -> RegistryValue {
    use ecad_model::registry::Value as V;
    match r.value {
        V::Length(x) | V::Number(x) => RegistryValue::Number(x),
        V::Choice(w) => RegistryValue::Text(w.to_string()),
        V::Flag(b) => RegistryValue::Text(ecad_model::naming::words::flag_word(b).to_string()),
        V::Text(t) => RegistryValue::Text(t.to_string()),
        V::OwnStyle(id) => RegistryValue::Text(ecad_model::StyleRef::Own(id).text()),
        V::Size(s) => RegistryValue::Text(s.to_string()),
        V::Colours(c) => RegistryValue::Text(c.to_string()),
        V::Colour(c) => RegistryValue::Text(c.to_string()),
        V::Sheet(s) => RegistryValue::Text(s.text()),
        V::Margins(m) => RegistryValue::Text(ecad_model::document::sheet::margins_text(&m)),
        V::CoreColours(c) => RegistryValue::Text(c.to_string()),
        V::CoreOffer(c) => RegistryValue::Text(c.to_string()),
    }
}

/// A default's or a style field's value as an agent reads it: a length or number, else its text.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
#[serde(untagged)]
pub enum RegistryValue {
    /// A length (mm) or a number.
    Number(f64),
    /// Any other value, as its text (a word, a size, a colour, a style…).
    Text(String),
}

/// One default as `defaults` lists it: its key and words, its built-in value, the levels it may be
/// set at, and its value where it was resolved with the level it came from.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct DefaultEntry {
    /// The key (`text.tag.height`, `symbol.<symbol>.<field>`).
    pub key: String,
    /// Its name in words.
    pub label: String,
    /// Its group.
    pub group: String,
    /// What kind of value it holds (`length`, `choice`, `text`…).
    pub kind: String,
    /// The built-in value (null: none).
    pub builtin: Option<RegistryValue>,
    /// The levels it may be set at (`standard`, `project`, `page`, `object`).
    pub levels: Vec<String>,
    /// Its value where it was resolved (null: none).
    pub value: Option<RegistryValue>,
    /// The level the value came from (null: none).
    pub from: Option<String>,
    /// After `setdefault`: whether anything changed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub changed: Option<bool>,
}

/// One registry entry as `defaults` lists it, resolved at `at`.
pub(crate) fn entry_reply(doc: &Document, e: &Entry, at: Scope) -> DefaultEntry {
    let r = ecad_model::registry::resolve(doc, e, at);
    let builtin = Resolved { value: e.builtin(), from: Source::Builtin };
    DefaultEntry {
        key: e.key.to_string(),
        label: e.label.to_string(),
        group: e.group.to_string(),
        kind: e.kind_word().to_string(),
        builtin: Some(registry_value(&builtin)),
        levels: e.levels.iter().map(|l| level_word(*l).to_string()).collect(),
        value: Some(registry_value(&r)),
        from: Some(r.from.as_str().to_string()),
        changed: None,
    }
}

/// A project symbol's family entry (`symbol.<symbol>.<field>`) as `defaults` lists it.
pub(crate) fn family_entry(doc: &Document, symbol: &str, field: crate::defaults::symbols::Field) -> DefaultEntry {
    use crate::defaults::symbols::{family_key, own_value, resolve_for};
    let r = resolve_for(doc, symbol, field);
    DefaultEntry {
        key: family_key(symbol, field),
        label: format!("{}: {symbol}", field.label()),
        group: "Project symbols".to_string(),
        kind: "text".to_string(),
        builtin: own_value(doc, symbol, field).map(|(v, _)| RegistryValue::Text(v)),
        levels: if field.overridable() { vec!["standard".to_string(), "project".to_string()] } else { Vec::new() },
        value: r.as_ref().map(|(v, _)| RegistryValue::Text(v.clone())),
        from: r.map(|(_, s)| s.as_str().to_string()),
        changed: None,
    }
}

// ---------------------------------------------------------------- the commands

/// Most rows `pagetexts` returns.
pub(crate) const MAX_TEXT_ROWS: usize = 5_000;

/// Every derived text on a page, hidden ones too. Read only.
#[derive(Serialize, Deserialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
pub struct PagetextsParams {
    /// The page (default: the page shown).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page: Option<PageId>,
}

/// A derived text of a page as `pagetexts` lists it.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct PageTextRow {
    /// Its symbol.
    pub representation: RepresentationId,
    /// The symbol's device (null: not a device's).
    pub component: Option<DeviceId>,
    /// Its kind (`tag`, `point_label`…).
    pub kind: String,
    /// What it says.
    pub value: String,
    /// Where it sits.
    pub at: Point,
    /// Its justification (`LB`, `RT`…).
    pub justify: String,
    /// Its height.
    pub height: f64,
    /// `bold` or `regular`.
    pub weight: String,
    /// Whether it is drawn.
    pub shown: bool,
    /// Whether it was moved by hand.
    pub moved: bool,
    /// Whether it overlaps another text.
    pub overlaps: bool,
    /// Its box: two opposite corners.
    #[serde(rename = "box")]
    pub bounds: [Point; 2],
    /// A connection point label: its connection point.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub connection_point: Option<ConnectionPointId>,
}

/// What `pagetexts` answers: the texts, and how many more there are past the most it lists.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct PagetextsReply {
    /// The texts.
    pub texts: Vec<PageTextRow>,
    /// How many texts were left out (absent: none).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub more: Option<usize>,
}

impl Reply for PagetextsReply {}

/// `pagetexts`: every derived text on a page.
pub enum Pagetexts {}
impl Request for Pagetexts {
    const ID: &'static str = "pagetexts";
    type Params = PagetextsParams;
    type Reply = PagetextsReply;
}

impl Generic for Pagetexts {
    const TITLE: &'static str = "Page Texts";
    const PAGES: Pages = Pages::ReadAnywhere;
    const ACCESS: Access = Access::Reads;

    fn run(p: PagetextsParams, cx: &mut Cx<'_>) -> Result<Outcome<PagetextsReply>, CmdError> {
        let page = text_page(cx.doc, p.page, cx.page)?;
        Ok(Outcome::answer(pagetexts_reply(cx.doc, page, cx.look)))
    }
}

/// The rows of `pagetexts` for `page`, measured with `metrics`.
pub(crate) fn pagetexts_reply(doc: &Document, page: PageId, look: &dyn Look) -> PagetextsReply {
    use crate::devices::text_place::{justify_code, text_box};
    use ecad_model::look::TextStyle;
    use ecad_model::objects::styles::text::Weight;
    let all = crate::devices::texts::all_texts_measured(doc, page, None, look);
    let more = all.len().saturating_sub(MAX_TEXT_ROWS);
    let texts: Vec<PageTextRow> = all
        .iter()
        .take(MAX_TEXT_ROWS)
        .map(|t| {
            let d = &t.text;
            let kind = crate::devices::texts::kind_of(d.of);
            let style = look.text_style(doc, kind);
            let w = look.width(doc, kind, TextStyle { height: d.height, ..style }, &d.value);
            let (lo, hi) = text_box(w, d.height, d.at, d.halign, d.valign);
            let component = doc.representations().get(&d.rep).and_then(|r| match r.subject {
                Subject::Device(c) => Some(c),
                _ => None,
            });
            let weight = match style.weight {
                Weight::Bold => "bold",
                Weight::Regular => "regular",
            };
            PageTextRow {
                representation: d.rep,
                component,
                kind: kind.word().to_string(),
                value: d.value.clone(),
                at: Point(d.at),
                justify: justify_code(d.halign, d.valign).to_string(),
                height: d.height,
                weight: weight.to_string(),
                shown: t.shown,
                moved: t.moved,
                overlaps: t.overlaps,
                bounds: [Point(lo), Point(hi)],
                connection_point: match d.of {
                    TextOf::ConnectionPoint(id) => Some(id),
                    _ => None,
                },
            }
        })
        .collect();
    PagetextsReply { texts, more: (more > 0).then_some(more) }
}

/// Moves a symbol's tag or connection point label to a page point (`to`, stored in the symbol's frame), or with
/// `reset: true` back to its computed place.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MovetextParams {
    /// The symbol.
    pub representation: RepresentationId,
    /// Tag (default) or point_label.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<TextKind>,
    /// The connection point whose label moves (point_label).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub connection_point: Option<ConnectionPointId>,
    /// The page point the text moves to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<Point>,
    /// The text's justification: "RT", "LB", … (default: as it is).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub justify: Option<String>,
    /// Back to the computed place (`to` is not read).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reset: Option<bool>,
}

/// What `movetext` answers: the text and where it is now.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct MovetextReply {
    /// The symbol.
    pub representation: RepresentationId,
    /// The text's kind.
    pub kind: TextKind,
    /// Where it was placed (null: back at its computed place).
    pub at: Option<Point>,
    /// Its justification now (null: not drawn).
    pub justify: Option<String>,
    /// Whether anything changed.
    pub changed: bool,
}

impl Reply for MovetextReply {}

/// `movetext`: a symbol's tag or connection point label moved.
pub enum Movetext {}
impl Request for Movetext {
    const ID: &'static str = "movetext";
    type Params = MovetextParams;
    type Reply = MovetextReply;
}

impl Generic for Movetext {
    const TITLE: &'static str = "Move Text";

    fn run(p: MovetextParams, cx: &mut Cx<'_>) -> Result<Outcome<MovetextReply>, CmdError> {
        let rep = p.representation;
        let kind = p.kind.unwrap_or(TextKind::Tag);
        let connection_point = p.connection_point;
        let to = match p.to {
            _ if p.reset == Some(true) => None,
            Some(p) => Some(p.0),
            None => return Err(CmdError::refused(BAD_POINT)),
        };
        let justify = justify(p.justify.as_deref())?;
        let look = cx.look;
        let doc = cx.doc;
        let t = move_target(doc, rep, kind, connection_point)?;
        let current = current_text(doc, rep, &t, look).map(|x| (x.text.halign, x.text.valign));
        let plan = plan_move(doc, rep, kind, &t, to, justify, current)?;
        let changed = plan.op.is_some();
        let placed = plan.after.is_some();
        Ok(Outcome::edit_then(plan.label, plan.op.into_iter().collect(), move |doc| {
            let now = move_target(doc, rep, kind, connection_point).ok().and_then(|t| current_text(doc, rep, &t, look));
            MovetextReply {
                representation: rep,
                kind,
                at: if placed { now.as_ref().map(|t| Point(t.text.at)) } else { None },
                justify: now.as_ref().map(|t| crate::devices::text_place::justify_code(t.text.halign, t.text.valign).to_string()),
                changed,
            }
        }))
    }
}

/// The text `t` names as drawn now.
fn current_text(doc: &Document, rep: RepresentationId, t: &MoveTarget, look: &dyn Look) -> Option<crate::devices::texts::PageText> {
    crate::devices::texts::all_texts_measured(doc, t.page, None, look).into_iter().find(|x| x.text.rep == rep && x.text.of == t.of)
}

/// The level a `showtext` call set, and its page when that is the page level.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShownAt {
    /// One symbol.
    Symbol,
    /// A device.
    Device,
    /// A page (`None`: not known).
    Page(Option<PageId>),
    /// A wire or the project.
    Elsewhere,
}

/// What `showtext` says after a change at `at` (`changed`: whether it did): `Tag -X01 hidden on this
/// symbol.`…
pub fn showtext_echo(doc: &Document, at: ShownAt, changed: bool, kind: TextKind, show: &str, component: Option<DeviceId>) -> String {
    let what = kind.words();
    let mut what = what.to_string();
    if let Some(first) = what.get(..1) {
        what = format!("{}{}", first.to_ascii_uppercase(), what.get(1..).unwrap_or_default());
    }
    let tag = component.map(|c| crate::devices::tags::tag_words(doc, c));
    let subject = match (&tag, kind) {
        (Some(t), TextKind::Tag) => format!("{what} {t}"),
        _ => what,
    };
    let done = if <ecad_model::look::Shown as ecad_model::Word>::parse(show).unwrap_or_default() == ecad_model::look::Shown::Off {
        "hidden"
    } else {
        "shown"
    };
    let place = match at {
        ShownAt::Symbol => "on this symbol".to_string(),
        ShownAt::Device => format!("for {}", tag.clone().unwrap_or_default()),
        ShownAt::Page(page) => {
            page.map_or_else(|| "on this page".to_string(), |p| format!("on page {}", crate::references::cables::page_number(doc, p)))
        }
        ShownAt::Elsewhere => "in the project".to_string(),
    };
    let mut line = format!("{subject} {done} {place}.");
    let strip = component.is_some_and(|c| crate::terminal_strips::strip_of(doc, c).is_some());
    if at == ShownAt::Device && kind == TextKind::Tag && strip {
        line.push_str(" Strip tags show once per run unless you set a symbol.");
    }
    if !changed {
        line = format!("{subject} is already {done} {place}.");
    }
    line
}

/// The `movetext` call that names text `of` of representation `rep`.
pub fn movetext_call(rep: RepresentationId, of: TextOf) -> MovetextParams {
    match of {
        TextOf::ConnectionPoint(t) => {
            MovetextParams { kind: Some(TextKind::PointLabel), connection_point: Some(t), ..MovetextParams::default_for(rep) }
        }
        _ => MovetextParams { kind: Some(TextKind::Tag), ..MovetextParams::default_for(rep) },
    }
}

impl MovetextParams {
    /// A call naming `rep` and nothing else.
    fn default_for(representation: RepresentationId) -> MovetextParams {
        MovetextParams { representation, kind: None, connection_point: None, to: None, justify: None, reset: None }
    }
}
