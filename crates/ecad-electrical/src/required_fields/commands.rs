//! `fieldrules` (read), `fieldrule` (set one field's rule at a level) and `applyfielddefaults` (take the
//! company's values again: every project rule removed, one transaction) and `requirenofields` (no field required, one
//! transaction).

use ecad_model::Op;
use ecad_model::objects::fields::{FieldId, FieldName, FieldRule, Object, RuleLevel};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::commands::run::{Access, Cx, Generic, Outcome, Pages, Reply, Request};
use crate::error::CmdError;
use crate::required_fields::{Shown, required, shown, source_word};

/// One field as the project resolves it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct FieldRow {
    /// Its word (`part.supplier_part_no`): what `fieldrule` takes.
    pub field: String,
    /// Its object type's word (`part`).
    pub object: String,
    /// Its own name.
    pub label: String,
    /// Whether a complete object needs it.
    pub required: bool,
    /// Which level said so: `builtin`, `standard` or `project`.
    pub required_from: String,
    /// The name it is shown by.
    pub shown_as: String,
    /// Which level named it (`builtin`: its own name).
    pub name_from: String,
    /// A user field's: how many objects have a value in it, shown or not.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub values: Option<usize>,
}

/// The rows of `fields`, a user field's with how many objects have a value in it.
fn rows(doc: &ecad_model::Document, fields: impl Iterator<Item = FieldId>) -> Vec<FieldRow> {
    let fields: Vec<_> = fields.collect();
    let held = if fields.iter().any(|f| f.user_no().is_some()) { crate::user_fields::held(doc) } else { Default::default() };
    let values = |f: FieldId| f.user_no().map(|_| held.get(&f).copied().unwrap_or_default());
    fields.into_iter().map(|f| FieldRow { values: values(f), ..row(doc, f) }).collect()
}

/// The row of `field` in `doc`.
pub fn row(doc: &ecad_model::Document, field: FieldId) -> FieldRow {
    let (req, rf) = required(doc, field);
    let (name, nf) = shown(doc, field);
    FieldRow {
        field: field.word().into(),
        object: ecad_model::Word::word(field.object()).into(),
        label: field.label().into(),
        required: req,
        required_from: source_word(rf).into(),
        shown_as: match name {
            Shown::Own(l) => l.to_string(),
            Shown::Named(n) => n,
        },
        name_from: source_word(nf).into(),
        values: None,
    }
}

fn field_of(word: &str) -> Result<FieldId, CmdError> {
    FieldId::parse(word.trim())
        .ok_or_else(|| CmdError::input(format!("No field \"{}\". `fieldrules` lists them (`part.supplier_part_no`, `cable.length` …).", word.trim())))
}

pub(crate) fn level_of(word: Option<&str>) -> Result<RuleLevel, CmdError> {
    match word.map(|w| w.trim().to_ascii_lowercase()).as_deref() {
        None | Some("project") => Ok(RuleLevel::Project),
        Some("standard") => Ok(RuleLevel::Standard),
        Some(w) => Err(CmdError::input(format!("`level` is project or standard, not \"{w}\"."))),
    }
}

/// The fields and how the project resolves each: required or not, the name shown, and which level
/// said so. Read only.
#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FieldrulesParams {
    /// Only this object type: device, part, item, panel_part, wire, cable, cable_type, strip, connector, plc, page,
    /// designation, project.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub object: Option<String>,
}

/// What `fieldrules` answers.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct FieldrulesReply {
    pub fields: Vec<FieldRow>,
}

impl Reply for FieldrulesReply {}

/// `fieldrules`: the fields as the project resolves them.
pub enum Fieldrules {}
impl Request for Fieldrules {
    const ID: &'static str = "fieldrules";
    type Params = FieldrulesParams;
    type Reply = FieldrulesReply;
}

impl Generic for Fieldrules {
    const TITLE: &'static str = "Required Fields";
    const PAGES: Pages = Pages::Any;
    const ACCESS: Access = Access::Reads;

    fn run(p: FieldrulesParams, cx: &mut Cx<'_>) -> Result<Outcome<FieldrulesReply>, CmdError> {
        let object = match p.object.as_deref() {
            None => None,
            Some(w) => Some(<Object as ecad_model::Word>::parse(w.trim()).ok_or_else(|| {
                CmdError::input(format!("No object type \"{}\" (allowed: {}).", w.trim(), <Object as ecad_model::Word>::WORDS.join(", ")))
            })?),
        };
        let fields = rows(cx.doc, FieldId::ALL.into_iter().filter(|f| object.is_none_or(|o| f.object() == o)));
        Ok(Outcome::answer(FieldrulesReply { fields }))
    }
}

/// Sets one field's rule at a level (project by default; standard: the company's values, the project
/// must have a standard). A user field (`device.user_1` to `_5`, and the same for `cable`, `enclosure`, `item` and
/// `page`) takes a `name` only, and is not shown while it has none. `required`: yes, no, or inherit (the level below decides). `name`: the name
/// shown, 1 to 40 characters; "" takes the level below's. `reset: true` removes the level's rule. One
/// transaction.
#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FieldruleParams {
    /// The field's word (`part.supplier_part_no`; see `fieldrules`).
    pub field: String,
    /// project (default) or standard.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level: Option<String>,
    /// yes, no or inherit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub required: Option<String>,
    /// The name shown; "" takes the level below's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// true: remove this level's rule for the field.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reset: Option<bool>,
}

/// What `fieldrule` answers: the field as resolved after the change.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct FieldruleReply {
    #[serde(flatten)]
    pub row: FieldRow,
    /// Whether the rule changed.
    pub changed: bool,
}

impl Reply for FieldruleReply {}

/// `fieldrule`: one field's rule set at a level.
pub enum Fieldrule {}
impl Request for Fieldrule {
    const ID: &'static str = "fieldrule";
    type Params = FieldruleParams;
    type Reply = FieldruleReply;
}

/// The rule `p` makes of `before`.
fn rule_after(field: FieldId, before: Option<&FieldRule>, p: &FieldruleParams) -> Result<Option<FieldRule>, CmdError> {
    if p.reset.unwrap_or(false) {
        if p.required.is_some() || p.name.is_some() {
            return Err(CmdError::input("`reset` takes no `required` or `name`."));
        }
        return Ok(None);
    }
    if p.required.is_none() && p.name.is_none() {
        return Err(CmdError::input("Give `required` (yes, no, inherit), `name`, or `reset: true`."));
    }
    if p.required.is_some() && field.user_no().is_some() {
        return Err(CmdError::input("A user field is never required: give it a `name`, or \"\" for none."));
    }
    let mut r = before.cloned().unwrap_or_default();
    if let Some(w) = &p.required {
        r.required = match w.trim().to_ascii_lowercase().as_str() {
            "inherit" => None,
            other => Some(
                ecad_model::naming::words::flag(other)
                    .ok_or_else(|| CmdError::input(format!("`required` is yes, no or inherit, not \"{}\".", w.trim())))?,
            ),
        };
    }
    if let Some(n) = &p.name {
        r.name = match n.trim() {
            "" => None,
            t => Some(
                FieldName::new(t)
                    .map_err(|_| CmdError::input(format!("A field's name is 1 to {} characters with no control characters.", FieldName::MAX)))?,
            ),
        };
    }
    Ok((!r.is_empty()).then_some(r))
}

impl Generic for Fieldrule {
    const TITLE: &'static str = "Field Rule";
    const PAGES: Pages = Pages::Any;

    fn run(p: FieldruleParams, cx: &mut Cx<'_>) -> Result<Outcome<FieldruleReply>, CmdError> {
        let field = field_of(&p.field)?;
        let at = level_of(p.level.as_deref())?;
        let rules = match at {
            RuleLevel::Project => &cx.doc.settings().fields,
            RuleLevel::Standard => match cx.doc.standard() {
                Some(s) => &s.fields,
                None => {
                    return Err(CmdError::refused(
                        "The project has no standard to hold the company's values: make one first (`standard {\"new\": …}`).",
                    ));
                }
            },
        };
        let before = rules.get(&field).cloned();
        let after = rule_after(field, before.as_ref(), &p)?;
        let changed = before != after;
        let ops = if changed { vec![Op::SetFieldRule { at, field, before, after }] } else { Vec::new() };
        Ok(Outcome::edit_then(format!("Field rule {}", field.label()), ops, move |doc| FieldruleReply {
            row: rows(doc, std::iter::once(field)).pop().unwrap_or_else(|| row(doc, field)),
            changed,
        }))
    }
}

/// Takes the company's values again: every rule the project set is removed, so each field follows
/// the project's standard (or the built-in). The names of its user fields stay. One transaction.
#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ApplyfielddefaultsParams {
    /// true: only answer which rules would be removed, and change nothing (what Settings asks before it applies).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preview: Option<bool>,
}

/// What `applyfielddefaults` answers.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ApplyfielddefaultsReply {
    /// The fields whose project rule was removed (with `preview`, would be).
    pub cleared: Vec<String>,
}

impl Reply for ApplyfielddefaultsReply {}

/// `applyfielddefaults`: the project's field rules removed.
pub enum Applyfielddefaults {}
impl Request for Applyfielddefaults {
    const ID: &'static str = "applyfielddefaults";
    type Params = ApplyfielddefaultsParams;
    type Reply = ApplyfielddefaultsReply;
}

impl Generic for Applyfielddefaults {
    const TITLE: &'static str = "Apply Company Defaults";
    const PAGES: Pages = Pages::Any;

    fn run(p: ApplyfielddefaultsParams, cx: &mut Cx<'_>) -> Result<Outcome<ApplyfielddefaultsReply>, CmdError> {
        let rules: Vec<_> = cx.doc.settings().fields.iter().filter(|(f, _)| f.user_no().is_none()).collect();
        let cleared = rules.iter().map(|(f, _)| f.word().to_string()).collect();
        if p.preview.unwrap_or(false) {
            return Ok(Outcome::answer(ApplyfielddefaultsReply { cleared }));
        }
        let ops =
            rules.iter().map(|(f, r)| Op::SetFieldRule { at: RuleLevel::Project, field: **f, before: Some((*r).clone()), after: None }).collect();
        Ok(Outcome::edit_if_any("Apply company defaults", ops, ApplyfielddefaultsReply { cleared }))
    }
}

/// No field is required: every field the project still requires is set as not required, at the project's level. The names
/// the fields are shown by stay. One transaction.
#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(extend("properties" = {}))]
pub struct RequirenofieldsParams {}

/// What `requirenofields` answers.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct RequirenofieldsReply {
    /// The fields that were required.
    pub cleared: Vec<String>,
}

impl Reply for RequirenofieldsReply {}

/// `requirenofields`: no field required.
pub enum Requirenofields {}
impl Request for Requirenofields {
    const ID: &'static str = "requirenofields";
    type Params = RequirenofieldsParams;
    type Reply = RequirenofieldsReply;
}

impl Generic for Requirenofields {
    const TITLE: &'static str = "Require No Fields";
    const PAGES: Pages = Pages::Any;

    fn run(_: RequirenofieldsParams, cx: &mut Cx<'_>) -> Result<Outcome<RequirenofieldsReply>, CmdError> {
        let on: Vec<FieldId> = FieldId::ALL.into_iter().filter(|f| required(cx.doc, *f).0).collect();
        let ops = on
            .iter()
            .map(|f| {
                let before = cx.doc.settings().fields.get(f).cloned();
                let after = FieldRule { required: Some(false), ..before.clone().unwrap_or_default() };
                Op::SetFieldRule { at: RuleLevel::Project, field: *f, before, after: Some(after) }
            })
            .collect();
        let cleared = on.iter().map(|f| f.word().to_string()).collect();
        Ok(Outcome::edit_if_any("Require no fields", ops, RequirenofieldsReply { cleared }))
    }
}
