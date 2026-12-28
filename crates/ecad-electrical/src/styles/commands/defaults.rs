//! The rules of the command `setdefault`, the one writer for the Standards screen and the
//! inspector's "change at level" and Reset.
//!
//! # Semantics
//! It writes a registry entry's value at one level through the same stored values the registry
//! reads ([`ecad_model::registry::resolve`]): the project property of the entry's key, or the project
//! setting behind it ([`ProjectSource::Settings`], through [`Op::SetProjectSettings`]); a page's
//! property; a device's, conductor's or symbol's property (`text.<rep>.<rest>` on its component).
//! No new op and no new stored field. A call that changes nothing has no ops. A reset removes the
//! level's value, so the entry resolves one level further out.
//!
//! The standard level writes the project's standard's value (`SetProperty` on
//! `ObjectRef::Standard`); it is refused while the project uses IEC (built in). A style choice
//! ([`ecad_model::registry::Kind::Style`]) takes a style's ID or name and stores the ID.
//!
//! A symbol's family entry (`symbol.<key>.<field>`, [`crate::defaults::symbols::family`]) is
//! written at the project level only ([`plan_family`]).
//!
//! Excluded: any entry's levels, which only the registry sets.

use ecad_model::{DeviceId, Document, Noun, ObjectRef, Op, PageId, ProjectSettings, RepresentationId, WireId};

use crate::defaults::{self};
use ecad_model::registry::{Entry, Level, ProjectSource};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::commands::input::{Said, TextOrNumber, Words};
use crate::commands::request::{Reply, Request};
use crate::commands::run::{Access, Cx, Generic, Outcome, Pages};
use crate::error::CmdError;
use crate::styles::commands::text::DefaultEntry;
use ecad_model::registry::Scope;

/// Refusals, in words.
pub const STANDARD_READ_ONLY: &str = "This project uses IEC (built in). Make a standard first (`standard {new}`).";
pub const NEEDS_VALUE: &str = "Give a `value`, or `reset: true` to remove this level's value.";
pub const NEEDS_OBJECT: &str = "The object level needs a `device`, `wire` or `representation`.";
/// A call with both a value and a reset.
pub(crate) const NOT_BOTH: &str = "Give either `value` or `reset: true`, not both.";

/// The words of a level in `defaults` and here.
pub fn level_word(l: Level) -> &'static str {
    match l {
        Level::Standard => "standard",
        Level::Project => "project",
        Level::Page => "page",
        Level::Object => "object",
    }
}

/// A level as a call names it (`symbol` and `device` are the object level too).
impl Words for Level {
    const WORDS: &'static [&'static str] = &["standard", "project", "page", "object"];

    fn read(text: &str) -> Option<Level> {
        match text.trim().to_ascii_lowercase().as_str() {
            "standard" => Some(Level::Standard),
            "project" => Some(Level::Project),
            "page" => Some(Level::Page),
            "object" | "symbol" | "device" => Some(Level::Object),
            _ => None,
        }
    }
}

/// `"`text.tag.height` cannot be set at page level. It can be set at: project, object."`
pub(crate) fn level_refused(entry: &Entry, level: Level) -> String {
    let allowed: Vec<&str> = entry.levels.iter().filter(|l| **l != Level::Standard).map(|l| level_word(*l)).collect();
    if allowed.is_empty() {
        return format!("`{}` cannot be set at {} level; it has only its built-in value.", entry.key, level_word(level));
    }
    format!("`{}` cannot be set at {} level. It can be set at: {}.", entry.key, level_word(level), allowed.join(", "))
}

/// The text a value is stored as: a number as short as it reads, a word as registered, a prefix
/// as Tag Settings writes it (letters, upper case, no `-`), other text trimmed. `typed` is the value
/// as given (a number as JSON writes it).
///
/// # Errors
/// The value is not valid for the entry, in words.
pub(crate) fn stored_text(entry: &Entry, typed: &str) -> Result<String, CmdError> {
    if entry.key == defaults::wires::INCOMING_SUPPLY.key {
        return crate::wires::incoming::stored(typed);
    }
    if entry.key == defaults::wires::INCOMING_PROTECTED_AT.key {
        return crate::wires::incoming::stored_amps(typed);
    }
    if entry.key == defaults::wires::MINIMUM_SIZES.key {
        return crate::wires::minimum::stored_list(typed);
    }
    let parsed = entry.parse_input(typed).ok_or_else(|| bad_value(entry))?;
    if is_prefix(entry) {
        return crate::devices::valid_prefix(typed).ok_or_else(|| bad_value(entry));
    }
    Ok(match parsed {
        ecad_model::registry::Value::Length(x) | ecad_model::registry::Value::Number(x) => format!("{x}"),
        ecad_model::registry::Value::Choice(w) => w.to_string(),
        ecad_model::registry::Value::Flag(b) => ecad_model::naming::words::flag_word(b).to_string(),
        ecad_model::registry::Value::Size(s) => s.to_string(),
        ecad_model::registry::Value::Colours(c) => c.to_string(),
        ecad_model::registry::Value::Colour(c) => c.to_string(),
        ecad_model::registry::Value::Sheet(s) => s.text(),
        ecad_model::registry::Value::Margins(m) => ecad_model::document::sheet::margins_text(&m),
        ecad_model::registry::Value::CoreColours(c) => c.to_string(),
        ecad_model::registry::Value::CoreOffer(c) => c.to_string(),
        ecad_model::registry::Value::CableVoltage(v) => v.to_string(),
        ecad_model::registry::Value::Packs(p) => p.to_string(),
        ecad_model::registry::Value::Text(t) => t.trim().to_string(),
        ecad_model::registry::Value::OwnStyle(id) => ecad_model::StyleRef::Own(id).text(),
    })
}

/// What a value of `entry` must be, in words.
fn bad_value(entry: &Entry) -> CmdError {
    CmdError::refused(match entry.kind {
        ecad_model::registry::Kind::Length { min, max } => format!("`{}` is a length from {min} to {max} mm.", entry.key),
        ecad_model::registry::Kind::Number { min, max } => format!("`{}` is a number from {min} to {max}.", entry.key),
        ecad_model::registry::Kind::Choice(words) => format!("`{}` is one of: {}.", entry.key, words.join(", ")),
        ecad_model::registry::Kind::Flag => format!("`{}` is yes or no.", entry.key),
        _ if entry.key == defaults::wires::WIRING_NUMBER_PATTERN.key => defaults::wires::NUMBER_PATTERN_RULE.to_string(),
        _ if is_prefix(entry) => format!("A prefix is 1 to {} letters, for example K or SR.", crate::devices::MAX_PREFIX_LETTERS),
        ecad_model::registry::Kind::Text { max_chars } | ecad_model::registry::Kind::Parsed { max_chars, .. } => {
            format!("`{}` is 1 to {max_chars} characters with no control characters, in its own form.", entry.key)
        }
        ecad_model::registry::Kind::Style(cat) => {
            format!("`{}` is a style of the {} catalogue: its ID or name (see `styles`).", entry.key, cat.catalogue)
        }
    })
}

/// A tag prefix entry (`symbol.<key>.prefix`, `terminal_block.<key>.prefix`).
fn is_prefix(entry: &Entry) -> bool {
    starter_key(entry).is_some()
}

/// The starter symbol key of a prefix entry.
fn starter_key(entry: &Entry) -> Option<&'static str> {
    // Its new starters' prefixes are in the `plc` area.
    let rest = entry.key.strip_prefix("symbol.").or_else(|| entry.key.strip_prefix("terminal_block.")).or_else(|| entry.key.strip_prefix("plc."))?;
    let key = rest.strip_suffix(".prefix")?;
    let starter: crate::symbols::StarterKey = ecad_model::Word::parse(key)?;
    defaults::symbols::prefix_entry(starter).filter(|e| e.key == entry.key).map(|_| key)
}

/// Set (or with `None` remove) starter `key`'s tag prefix in `s`, as Tag Settings writes it: the
/// starter's own prefix is stored as none.
pub(crate) fn set_tag_prefix(s: &mut ProjectSettings, key: &str, prefix: Option<&str>) {
    crate::devices::set_starter_prefix(s, key, prefix);
}

/// Write `value` (`None`: remove) into the project setting behind a [`ProjectSource::Settings`]
/// entry, as the setting's own command writes it.
///
/// # Errors
/// The entry has no setting this command knows (a registry entry added without a writer).
pub(crate) fn write_setting(entry: &Entry, s: &mut ProjectSettings, value: Option<&str>) -> Result<(), CmdError> {
    // `None` stores "not chosen", never the built-in's value.
    let number = |v: Option<&str>| v.and_then(|t| t.parse::<f64>().ok());
    // A whole number; the entry's kind has already checked its range.
    let whole =
        |v: Option<&str>| v.map(|t| t.trim().parse::<u32>().map_err(|_| CmdError::refused(format!("`{t}` must be a whole number.")))).transpose();
    let small = |n: u32| u8::try_from(n).unwrap_or(u8::MAX);
    match entry.key {
        k if k == ecad_model::look::WIRE_LABEL_HEIGHT_KEY => s.wiring.label_height = number(value),
        k if k == defaults::wires::WIRING_LABEL_RULE.key => {
            s.wiring.label_rule = value
                .map(|v| {
                    <ecad_model::connectivity::wiring::LabelRule as ecad_model::Word>::parse(v)
                        .ok_or_else(|| CmdError::refused(format!("`{v}` is not a label rule (net or each).")))
                })
                .transpose()?
        }
        k if k == defaults::wires::WIRING_LABEL_MIN_LENGTH.key => s.wiring.label_min_length = number(value),
        // Whole numbers and words; the entry's kind has checked the range.
        k if k == defaults::settings::TAG_PADDING.key => s.tag_padding = whole(value)?.map(small),
        k if k == defaults::settings::WIRE_DIGITS.key => s.wiring.digits = whole(value)?.map(small),
        k if k == defaults::settings::PAGE_NUMBER_STEP.key => s.page_number_step = whole(value)?,
        k if k == defaults::settings::COLOUR_STYLE.key => {
            s.wiring.colour_style = value.and_then(<ecad_model::geometry::colour::ColourWords as ecad_model::naming::words::Word>::parse)
        }
        k if k == defaults::settings::REFERENCE_STYLE.key => s.reference_style = value.and_then(ecad_model::ReferenceStyle::parse),
        _ => match starter_key(entry) {
            Some(key) => set_tag_prefix(s, key, value),
            None => return Err(CmdError::refused(format!("`{}` has no project setting this command can write.", entry.key))),
        },
    }
    Ok(())
}

/// What a `setdefault` call writes on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    Project,
    Page(PageId),
    Device(DeviceId),
    Wire(WireId),
    Symbol(RepresentationId),
}

/// The ops writing `value` (`None`: reset) for `entry` at `level` on `target`; empty when it is
/// already so.
///
/// # Errors
/// A level the entry does not allow, the standard level, or a missing target, in words.
pub fn ops(doc: &Document, entry: &Entry, level: Level, target: Target, value: Option<String>) -> Result<Vec<Op>, CmdError> {
    if level == Level::Standard && doc.standard().is_none() {
        return Err(CmdError::refused(STANDARD_READ_ONLY));
    }
    if level == Level::Object && crate::properties::commands::plc::is_typed_default(entry.key) {
        return Err(CmdError::refused(format!(
            "{} A PLC node's or slot's own value is its field: setprop {{\"device\": …, \"key\": \"{}\"}}.",
            level_refused(entry, level),
            entry.key
        )));
    }
    if !entry.allows(level) {
        return Err(CmdError::refused(level_refused(entry, level)));
    }
    // Turned off is as if never turned on, unless the standard has it on.
    let is_box = entry.key == defaults::wires::WIRING_LABEL_BOX.key && doc.standard().is_none();
    let value = value.filter(|v| !is_box || ecad_model::naming::words::flag(v) != Some(false));
    let property = |object: ObjectRef, props: Option<&ecad_model::Properties>, key: String| -> Result<Vec<Op>, CmdError> {
        let props = props.ok_or(CmdError::NotFound(Noun::Object))?;
        let before = props.get(&key).cloned();
        Ok(if before == value { Vec::new() } else { vec![Op::SetProperty { object, key, before, after: value.clone() }] })
    };
    match (level, target) {
        (Level::Project, _) => match entry.project {
            ProjectSource::Property => property(ObjectRef::Project, Some(doc.display()), entry.key.to_string()),
            ProjectSource::Settings(_) => {
                let before = doc.settings().clone();
                let mut after = before.clone();
                write_setting(entry, &mut after, value.as_deref())?;
                Ok(if after == before { Vec::new() } else { vec![Op::SetProjectSettings { before, after }] })
            }
        },
        // A page's type is its field, changed with `ModifyPage`.
        (Level::Page, Target::Page(pg)) if entry.key == ecad_model::document::sheet::PAGE_TYPE_KEY => {
            let before = doc.pages().get(&pg).ok_or(CmdError::NotFound(Noun::Object))?;
            let mut after = before.clone();
            after.page_type = match value.as_deref() {
                Some(v) => Some(ecad_model::StyleRef::parse(v).ok_or_else(|| CmdError::refused(format!("`{v}` is not a page type")))?),
                None => None,
            };
            Ok(if after == *before { Vec::new() } else { vec![Op::ModifyPage { id: pg, before: before.clone(), after }] })
        }
        (Level::Page, Target::Page(pg)) => property(ObjectRef::Page(pg), doc.pages().get(&pg).map(|p| &p.display), entry.key.to_string()),
        (Level::Object, Target::Symbol(rep)) => {
            let c = match doc.representations().get(&rep).map(|r| r.subject) {
                Some(ecad_model::Subject::Device(c)) => c,
                _ => return Err(CmdError::not_found("symbol", format!("No symbol {}.", rep.hex()))),
            };
            property(ObjectRef::Device(c), doc.devices().get(&c).map(|c| &c.properties), ecad_model::registry::symbol_key(entry.key, rep))
        }
        (Level::Object, Target::Device(c)) => property(ObjectRef::Device(c), doc.devices().get(&c).map(|c| &c.properties), entry.key.to_string()),
        // A wire's own type is its field, changed with `ModifyWire`.
        (Level::Object, Target::Wire(c)) if entry.key == ecad_model::connectivity::wiring::WIRE_TYPE => {
            let before = doc.wires().get(&c).ok_or(CmdError::NotFound(Noun::Wire))?;
            let mut after = before.clone();
            after.wire_type = match value.as_deref() {
                Some(v) => Some(ecad_model::StyleRef::parse(v).ok_or_else(|| CmdError::refused(format!("`{v}` is not a wire type")))?),
                None => None,
            };
            Ok(if after == *before { Vec::new() } else { vec![Op::ModifyWire { id: c, before: before.clone(), after }] })
        }
        (Level::Object, Target::Wire(c)) => property(ObjectRef::Wire(c), doc.wires().get(&c).map(|c| &c.display), entry.key.to_string()),
        (Level::Object, _) => Err(CmdError::refused(NEEDS_OBJECT)),
        (Level::Page, _) => Err(CmdError::refused("The page level needs a `page`.")),
        (Level::Standard, _) => property(ObjectRef::Standard, doc.standard().map(|s| &s.values), entry.key.to_string()),
    }
}

/// A value as a call gives it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Given {
    /// Text.
    Text(String),
    /// A number, as JSON writes it.
    Number(String),
}

/// What a call writes, before the project is read.
#[derive(Debug, Clone, PartialEq)]
pub enum Chosen {
    /// The stored text (`None`: reset).
    Stored(Option<String>),
    /// A style of catalogue `.0`, by ID or name, resolved in the project ([`ops_for`]).
    Style(&'static ecad_model::registry::styles::Catalogue, String),
}

/// What `entry` is given: `value`, or `reset`.
///
/// # Errors
/// Neither or both given, or a value the entry refuses.
pub(crate) fn chosen(entry: &Entry, value: Option<Given>, reset: bool) -> Result<Chosen, CmdError> {
    // A style choice names a style by ID or name, resolved in the project.
    if let (Some(Given::Text(v)), false, ecad_model::registry::Kind::Style(cat)) = (&value, reset, entry.kind) {
        return Ok(Chosen::Style(cat, v.clone()));
    }
    match (value, reset) {
        // An empty cover heading is allowed, stored as `none`.
        (Some(Given::Text(v)), false) if entry.key == defaults::pages::HEADING.key && v.trim().is_empty() => {
            Ok(Chosen::Stored(Some(defaults::pages::NO_HEADING.to_string())))
        }
        (Some(Given::Text(v) | Given::Number(v)), false) => Ok(Chosen::Stored(Some(stored_text(entry, &v)?))),
        (None, true) => Ok(Chosen::Stored(None)),
        (Some(_), true) => Err(CmdError::input(NOT_BOTH)),
        (None, false) => Err(CmdError::input(NEEDS_VALUE)),
    }
}

/// The object a call names for the object level.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Objects {
    pub representation: Option<RepresentationId>,
    pub component: Option<DeviceId>,
    pub conductor: Option<WireId>,
}

/// The target of `level`: the page `page` (else `shown`), or the object named.
///
/// # Errors
/// The object level with no object.
pub fn target(level: Level, page: Option<PageId>, shown: PageId, o: Objects) -> Result<Target, CmdError> {
    Ok(match level {
        Level::Project | Level::Standard => Target::Project,
        Level::Page => Target::Page(page.unwrap_or(shown)),
        Level::Object => match (o.representation, o.component, o.conductor) {
            (Some(r), _, _) => Target::Symbol(r),
            (None, Some(c), _) => Target::Device(c),
            (None, None, Some(c)) => Target::Wire(c),
            _ => return Err(CmdError::refused(NEEDS_OBJECT)),
        },
    })
}

/// The ops of a `setdefault` call: the chosen value (a style resolved in `doc`) for `entry` at
/// `level` on `target`.
///
/// # Errors
/// A style that does not exist, a page type a generated page cannot take, or [`ops`]' refusals.
pub(crate) fn ops_for(doc: &Document, entry: &Entry, level: Level, target: Target, chosen: Chosen) -> Result<Vec<Op>, CmdError> {
    let value = match chosen {
        Chosen::Style(cat, v) => Some(crate::styles::find(doc, cat, &v)?.text()),
        Chosen::Stored(v) => v,
    };
    // A generated page's type keeps its kind's position.
    if let (Target::Page(pg), Some(v)) = (target, value.as_deref())
        && entry.key == defaults::pages::PAGE_TYPE.key
    {
        crate::pages::page_types::newpage_type(doc, Some(v), crate::pages::generated::kind_of(doc, pg))?;
    }
    ops(doc, entry, level, target, value)
}

// ---------------------------------------------------------------- symbol family entries

/// A symbol family entry's change ([`plan_family`]).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct FamilySet {
    /// The symbol's key.
    pub symbol: String,
    pub field: crate::defaults::symbols::Field,
    /// The ops; none when nothing changes.
    pub ops: Vec<Op>,
}

/// `setdefault {key: symbol.<key>.<field>, level?: project, value | reset: true}` for a symbol's
/// family entry: the project level only. A prefix is written to the project's
/// `tag_prefixes`, a description or rating to the project property of the entry's key. `None` when
/// `key` names no family entry.
///
/// # Errors
/// Neither or both of a text value and `reset`; another level; a field the symbol keeps as its
/// own; a value the field does not take.
pub(crate) fn plan_family(doc: &Document, key: &str, level: Option<Level>, value: Option<Given>, reset: bool) -> Result<Option<FamilySet>, CmdError> {
    use crate::defaults::symbols::{self as family, Field};
    // Only `symbol.<key>.<field>` keys: any other key is "No default" for the caller to say.
    if !ecad_model::naming::keys::in_area(key.trim(), ecad_model::naming::keys::Area::Symbol) {
        return Ok(None);
    }
    let Some((symbol, field)) = family::family(doc, key) else { return Ok(None) };
    let value = match (value, reset) {
        (Some(Given::Text(v)), false) => Some(v.trim().to_string()),
        (None, true) => None,
        (Some(_), true) => return Err(CmdError::refused(NOT_BOTH)),
        _ => return Err(CmdError::refused(NEEDS_VALUE)),
    };
    if level.is_some_and(|l| l != Level::Project) {
        return Err(CmdError::refused(format!("{key} is set for the project; a symbol's own value is edited in the symbol.")));
    }
    if !field.overridable() {
        return Err(CmdError::refused(format!("{key} is the symbol's own: edit the symbol to change it.")));
    }
    if let Some(v) = &value
        && !field.accepts(v)
    {
        return Err(CmdError::refused(format!("{v} is not a {} ({} characters at most).", field.label().to_lowercase(), field.max_chars())));
    }
    let ops = match field {
        Field::Prefix => {
            let before = doc.settings().clone();
            let mut after = before.clone();
            let of = crate::symbols::catalogue::symbol_named(doc, &symbol)
                .ok_or_else(|| CmdError::not_found("symbol", format!("No symbol is named {symbol}.")))?;
            crate::devices::set_symbol_prefix(&mut after, of, value.as_deref());
            if after == before { Vec::new() } else { vec![Op::SetProjectSettings { before, after }] }
        }
        _ => {
            let k = family::family_property(doc, &symbol, field).unwrap_or_default();
            let before = doc.display().get(&k).cloned();
            if before == value { Vec::new() } else { vec![Op::SetProperty { object: ObjectRef::Project, key: k, before, after: value }] }
        }
    };
    Ok(Some(FamilySet { symbol, field, ops }))
}

/// The text a value given as JSON is stored as ([`stored_text`]), for the Standards
/// screen's field.
///
/// # Errors
/// Not text or a number, or not valid for the entry, in words.
pub fn json_stored_text(entry: &Entry, value: &serde_json::Value) -> Result<String, CmdError> {
    let typed = match value {
        serde_json::Value::String(s) => s.clone(),
        serde_json::Value::Number(n) => n.to_string(),
        _ => return Err(CmdError::input(format!("`value` for `{}` is a string or a number.", entry.key))),
    };
    stored_text(entry, &typed)
}

/// The `setdefault` call the Standards screen and the inspector run for a change (`None`: reset).
pub fn call(key: &str, level: Level, target: Target, value: Option<&str>) -> SetdefaultParams {
    let mut p = SetdefaultParams { key: key.to_string(), level: Some(Said(level)), ..SetdefaultParams::default() };
    match target {
        Target::Project => {}
        Target::Page(pg) => p.page = Some(pg),
        Target::Device(c) => p.device = Some(c),
        Target::Wire(c) => p.wire = Some(c),
        Target::Symbol(r) => p.representation = Some(r),
    }
    match value {
        Some(v) => p.value = Some(TextOrNumber::Text(v.to_string())),
        None => p.reset = Some(true),
    }
    p
}

// ---------------------------------------------------------------------------------------------
// The commands (generic: crate::commands::run)

/// Writes a default at a level, or with `reset: true` removes that level's value. The page level is the page
/// shown unless `page` is given. One transaction.
#[derive(Serialize, Deserialize, JsonSchema, Default, Debug, Clone, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct SetdefaultParams {
    /// A default's key (see `defaults`).
    pub key: String,
    /// Standard, project (the default), page or object (`symbol` and `device` are the object level too).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level: Option<Said<Level>>,
    /// The page level: the page (default the page shown).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page: Option<PageId>,
    /// The object level: a device.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device: Option<DeviceId>,
    /// The object level: a wire.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wire: Option<WireId>,
    /// The object level: a symbol.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub representation: Option<RepresentationId>,
    /// The value: text or a number.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<TextOrNumber>,
    /// true: remove this level's value.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reset: Option<bool>,
}

/// `setdefault`: a default written at a level, or a level's value removed.
pub enum Setdefault {}
impl Request for Setdefault {
    const ID: &'static str = "setdefault";
    type Params = SetdefaultParams;
    type Reply = DefaultEntry;
}

impl Reply for DefaultEntry {}

impl Generic for Setdefault {
    const TITLE: &'static str = "Set Default";

    fn check(p: &SetdefaultParams, registry: &ecad_model::registry::data::Registry) -> Result<(), CmdError> {
        // A registry entry's level and value are refused before the project is taken (as before).
        if let Some(entry) = registry.find(p.key.trim()) {
            chosen(entry, p.given(), p.reset.unwrap_or(false))?;
        }
        Ok(())
    }

    fn run(p: SetdefaultParams, cx: &mut Cx<'_>) -> Result<Outcome<DefaultEntry>, CmdError> {
        let key = p.key.trim().to_string();
        let reset = p.reset.unwrap_or(false);
        let given = p.given();
        let Some(entry) = cx.registry.find(&key) else {
            // A symbol's family entry, `symbol.<key>.<field>`.
            let Some(done) = plan_family(cx.doc, &key, p.level.map(|l| l.0), given, reset)? else {
                return Err(CmdError::not_found("default", format!("No default \"{key}\".")));
            };
            let label = format!("Default {}: {}", done.field.label(), done.symbol);
            let (symbol, field) = (done.symbol, done.field);
            let changed = !done.ops.is_empty();
            return Ok(Outcome::edit_then(label, done.ops, move |doc| DefaultEntry {
                changed: Some(changed),
                ..crate::styles::commands::text::family_entry(doc, &symbol, field)
            }));
        };
        let level = p.level.map_or(Level::Project, |l| l.0);
        let chosen = chosen(entry, given, reset)?;
        let objects = Objects { representation: p.representation, component: p.device, conductor: p.wire };
        let shown = cx.page.ok_or(CmdError::refused("page view not found"))?;
        let target = target(level, p.page, shown, objects)?;
        let mut ops = ops_for(cx.doc, entry, level, target, chosen)?;
        if entry.key == defaults::wires::INCOMING_SUPPLY.key {
            crate::wires::incoming::follow(cx.doc, &mut ops)?;
        }
        let changed = !ops.is_empty();
        Ok(Outcome::edit_then(format!("Default {}", entry.label), ops, move |doc| {
            let at = match target {
                Target::Project => Scope::project(),
                Target::Page(pg) => Scope::page(pg),
                Target::Device(c) => Scope::component(c),
                Target::Wire(c) => Scope { conductor: Some(c), ..Scope::project() },
                Target::Symbol(r) => Scope::symbol(doc, r),
            };
            DefaultEntry { changed: Some(changed), ..crate::styles::commands::text::entry_reply(doc, entry, at) }
        }))
    }
}

impl SetdefaultParams {
    /// The value given, as text or a number.
    fn given(&self) -> Option<Given> {
        self.value.as_ref().map(|v| match v {
            TextOrNumber::Text(t) => Given::Text(t.clone()),
            TextOrNumber::Number(n) => Given::Number(n.to_string()),
        })
    }
}

/// The defaults registry, resolved at a symbol, a device or a page, or for the project. Read only.
#[derive(Serialize, Deserialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
pub struct DefaultsParams {
    /// Only this group's entries ("Text", "Project symbols", …; any case).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<String>,
    /// Only this entry.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
    /// Resolve on this page.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page: Option<PageId>,
    /// Resolve for this device.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device: Option<DeviceId>,
    /// Resolve for this symbol (wins over `device` and `page`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub representation: Option<RepresentationId>,
}

/// What `defaults` answers: the defaults, resolved.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct DefaultsReply {
    /// The defaults.
    pub defaults: Vec<DefaultEntry>,
}

impl Reply for DefaultsReply {}

/// `defaults`: the defaults registry, resolved.
pub enum Defaults {}
impl Request for Defaults {
    const ID: &'static str = "defaults";
    type Params = DefaultsParams;
    type Reply = DefaultsReply;
}

impl Generic for Defaults {
    const TITLE: &'static str = "Defaults";
    const PAGES: Pages = Pages::Any;
    const ACCESS: Access = Access::Reads;

    fn run(p: DefaultsParams, cx: &mut Cx<'_>) -> Result<Outcome<DefaultsReply>, CmdError> {
        let group = p.group.map(|g| g.trim().to_string());
        let key = p.key.map(|k| k.trim().to_string());
        let doc = cx.doc;
        let at = super::text::scope(doc, p.representation, p.device, p.page)?;
        if let Some(k) = &key {
            super::text::default_key(doc, cx.registry, k)?;
        }
        let mut list: Vec<DefaultEntry> = cx
            .registry
            .entries()
            .filter(|e| group.as_deref().is_none_or(|g| e.group.eq_ignore_ascii_case(g)))
            .filter(|e| key.as_deref().is_none_or(|k| e.key == k))
            .map(|e| super::text::entry_reply(doc, e, at))
            .collect();
        // One line per field of each project symbol, and the asked-for family entry.
        let mut family = defaults::symbols::family_lines(doc);
        if let Some((sym, f)) = key.as_deref().and_then(|k| defaults::symbols::family(doc, k))
            && !family.contains(&(sym.clone(), f))
        {
            family.push((sym, f));
        }
        list.extend(
            family
                .into_iter()
                .filter(|_| group.as_deref().is_none_or(|g| g.eq_ignore_ascii_case("Project symbols")))
                .filter(|(sym, f)| key.as_deref().is_none_or(|k| k == defaults::symbols::family_key(sym, *f)))
                .map(|(sym, f)| super::text::family_entry(doc, &sym, f)),
        );
        Ok(Outcome::answer(DefaultsReply { defaults: list }))
    }
}
