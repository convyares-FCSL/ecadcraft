//! The text commands' rules: the texts of a page (`pagetexts`) and the scope the defaults list is resolved at
//! (`defaults`). Each function reads the document and returns the ops to commit and what to
//! report; the generic commands are declared at the end, measured with the look the runner gives
//! them. The text style table (`textstyle`) and which texts are shown (`showtext`) are the look's:
//! `ecad_drawing_style::text::commands`.

use ecad_model::Word;
use ecad_model::registry::{Entry, Resolved, Source};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use ecad_model::{ConnectionPointId, DeviceId, Document, PageId, RepresentationId, Subject};

use super::defaults::level_word;
use crate::commands::input::Point;
use crate::commands::request::{Reply, Request};
use crate::commands::run::{Access, Cx, Generic, Outcome, Pages};
use crate::defaults::{self};
use crate::devices::texts::TextOf;
use crate::error::CmdError;
use ecad_model::look::Look;
use ecad_model::registry::Scope;

/// Refusals.
pub use crate::fields::BAD_HEIGHT;
pub const BAD_JUSTIFY: &str = "Justify is two letters: L, C or R, then T, M or B.";
pub const NOT_A_SYMBOL: &str = "That representation is not a symbol.";

/// Whether a text is shown, as a call says it: its word, a yes/no word, or its panel label.
impl crate::commands::input::Words for ecad_model::look::ShowAs {
    const WORDS: &'static [&'static str] = <ecad_model::look::ShowAs as ecad_model::Word>::WORDS;

    fn read(text: &str) -> Option<Self> {
        ecad_model::look::ShowAs::from_input(text)
    }
}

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
            return Err(CmdError::not_found("representation", format!("No representation {}.", r.hex())));
        }
        return Ok(Scope::symbol(doc, r));
    }
    let mut at = Scope::project();
    if let Some(c) = component {
        if !doc.devices().contains_key(&c) {
            return Err(CmdError::not_found("component", format!("No component {}.", c.hex())));
        }
        at.component = Some(c);
    }
    if let Some(pg) = page {
        if !doc.pages().contains_key(&pg) {
            return Err(CmdError::not_found("page", format!("No page {}.", pg.hex())));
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
        return Err(CmdError::not_found("default", format!("No default \"{key}\".")));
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
        return Err(CmdError::not_found("page", format!("No page {}.", page.hex())));
    }
    Ok(page)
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
        V::CableVoltage(v) => RegistryValue::Text(v.to_string()),
        V::Packs(p) => RegistryValue::Text(p.to_string()),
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
    let builtin = Resolved { value: ecad_model::registry::default_of(doc, e), from: Source::Builtin };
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
    /// Its turn on the page: 0 (upright) or 90 (reading upwards).
    pub rotation: ecad_model::TextTurn,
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
    use ecad_model::objects::styles::text::Weight;
    let all = crate::devices::texts::all_texts_measured(doc, page, None, look);
    let more = all.len().saturating_sub(MAX_TEXT_ROWS);
    let boxes: Vec<_> = all.iter().map(|t| crate::devices::text_place::drawn_box(doc, &t.text, look)).collect();
    let mut shown: crate::wires::label_grid::Grid<usize> = Default::default();
    all.iter().zip(&boxes).enumerate().filter(|(_, (t, _))| t.shown).for_each(|(i, (_, b))| shown.insert(*b, i));
    let over = |i: usize, b: &crate::devices::text_place::TextBox| {
        shown.near(b).into_iter().filter(|j| **j != i).filter_map(|j| boxes.get(*j)).any(|o| crate::devices::text_place::overlap_area(b, o) > 0.0)
    };
    let texts: Vec<PageTextRow> = all
        .iter()
        .zip(&boxes)
        .enumerate()
        .take(MAX_TEXT_ROWS)
        .map(|(i, (t, b))| {
            let d = &t.text;
            let kind = d.kind;
            let style = look.text_style(doc, kind);
            let (lo, hi) = *b;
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
                justify: ecad_model::Justify::of(d.halign, d.valign).code(),
                height: d.height,
                weight: weight.to_string(),
                shown: t.shown,
                moved: t.moved,
                overlaps: t.shown && over(i, b),
                bounds: [Point(lo), Point(hi)],
                rotation: d.rotation,
                connection_point: match d.of {
                    TextOf::ConnectionPoint(id) => Some(id),
                    _ => None,
                },
            }
        })
        .collect();
    PagetextsReply { texts, more: (more > 0).then_some(more) }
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
    /// A wire.
    Wire,
    /// A cable or the project.
    Elsewhere,
}

/// What `showtext` says after a change at `at` (`changed`: whether it did): `Tag -X01 hidden on this
/// symbol.`…
pub fn showtext_echo(
    doc: &Document, at: ShownAt, changed: bool, kind: ecad_model::look::ShownText, show: ecad_model::look::ShowAs, component: Option<DeviceId>,
) -> String {
    let what = kind.words();
    let mut what = what.to_string();
    if let Some(first) = what.get(..1) {
        what = format!("{}{}", first.to_ascii_uppercase(), what.get(1..).unwrap_or_default());
    }
    let tag = component.map(|c| crate::devices::tags::tag_words(doc, c));
    let subject = match (&tag, kind) {
        (Some(t), ecad_model::look::ShownText::Tag) => format!("{what} {t}"),
        _ => what,
    };
    let done = if show == ecad_model::look::ShowAs::No { "hidden" } else { "shown" };
    let place = match at {
        ShownAt::Symbol => "on this symbol".to_string(),
        ShownAt::Device => format!("for {}", tag.clone().unwrap_or_default()),
        ShownAt::Page(page) => {
            page.map_or_else(|| "on this page".to_string(), |p| format!("on page {}", crate::references::cables::page_number(doc, p)))
        }
        ShownAt::Wire => "on this wire".to_string(),
        ShownAt::Elsewhere => "in the project".to_string(),
    };
    let mut line = format!("{subject} {done} {place}.");
    let strip = component.is_some_and(|c| crate::terminal_strips::strip_of(doc, c).is_some());
    if at == ShownAt::Device && kind == ecad_model::look::ShownText::Tag && strip {
        line.push_str(" Strip tags show once per run unless you set a symbol.");
    }
    if !changed {
        line = format!("{subject} is already {done} {place}.");
    }
    line
}
