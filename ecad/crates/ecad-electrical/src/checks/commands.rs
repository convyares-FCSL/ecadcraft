//! `checkrules` (read), `checkrule` (turn one check on or off at a level) and `ignorecheck` (ignore a row, or put it
//! back).

use ecad_model::Op;
use ecad_model::naming::text::Text;
use ecad_model::objects::checks::{CheckGroup, Finding, Ignore, MAX_REASON, check_on, switches};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::Kind;
use crate::commands::run::{Access, Cx, Generic, Outcome, Pages, Reply, Request};
use crate::error::CmdError;
use crate::required_fields::commands::level_of;
use crate::required_fields::source_word;

/// One check as the project resolves it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct CheckRuleRow {
    /// Its word (`supply-shorted`): what `checkrule` and `checks` take.
    pub check: String,
    /// What it finds, in words.
    pub label: String,
    /// Its group in Settings and the guide.
    pub group: String,
    /// Error, Warning or Info.
    pub severity: String,
    /// Whether it is on. One that is off makes no row, is in no count and holds no release.
    pub on: bool,
    /// Which level said so: `builtin` (none: every check is on), `standard` or `project`.
    pub from: String,
}

fn row(doc: &ecad_model::Document, check: Kind) -> CheckRuleRow {
    let (on, from) = check_on(doc.standard().map(|s| &s.checks), &doc.settings().checks, check);
    CheckRuleRow {
        check: check.name().into(),
        label: check.words().into(),
        group: check.group().label().into(),
        severity: check.severity().name().into(),
        on,
        from: source_word(from).into(),
    }
}

/// Every check there is, by group: whether it is on, and which level said so. Read only.
#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CheckrulesParams {
    /// Only this group's checks, by its name (`Terminal strips`); absent: every group's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<String>,
}

/// What `checkrules` answers.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct CheckrulesReply {
    pub checks: Vec<CheckRuleRow>,
}

impl Reply for CheckrulesReply {}

/// `checkrules`: the checks as the project resolves them.
pub enum Checkrules {}
impl Request for Checkrules {
    const ID: &'static str = "checkrules";
    type Params = CheckrulesParams;
    type Reply = CheckrulesReply;
}

impl Generic for Checkrules {
    const TITLE: &'static str = "Checks On or Off";
    const PAGES: Pages = Pages::Any;
    const ACCESS: Access = Access::Reads;

    fn run(p: CheckrulesParams, cx: &mut Cx<'_>) -> Result<Outcome<CheckrulesReply>, CmdError> {
        let group = match p.group.as_deref().map(str::trim) {
            None => None,
            Some(g) => Some(CheckGroup::ALL.into_iter().find(|x| x.label().eq_ignore_ascii_case(g)).ok_or_else(|| {
                let names: Vec<&str> = CheckGroup::ALL.iter().map(|g| g.label()).collect();
                CmdError::input(format!("No group of checks \"{g}\" (allowed: {}).", names.join("; ")))
            })?),
        };
        let checks = Kind::ALL.iter().filter(|k| group.is_none_or(|g| k.group() == g)).map(|k| row(cx.doc, *k)).collect();
        Ok(Outcome::answer(CheckrulesReply { checks }))
    }
}

/// Turns one check on or off at a level (project by default; standard: the company's choice, the project must have a
/// standard). A check that is off makes no row, is in no count and holds no release. One transaction.
#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CheckruleParams {
    /// The check's word (`supply-shorted`; see `checkrules`).
    pub check: String,
    /// yes, no or inherit (the level below decides; every check is on unless a level turns it off).
    pub on: String,
    /// project (default) or standard.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level: Option<String>,
}

/// What `checkrule` answers: the check as resolved after the change.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct CheckruleReply {
    #[serde(flatten)]
    pub row: CheckRuleRow,
    /// Whether the level's choice changed.
    pub changed: bool,
}

impl Reply for CheckruleReply {}

/// `checkrule`: one check on or off at a level.
pub enum Checkrule {}
impl Request for Checkrule {
    const ID: &'static str = "checkrule";
    type Params = CheckruleParams;
    type Reply = CheckruleReply;
}

impl Generic for Checkrule {
    const TITLE: &'static str = "Turn a Check On or Off";
    const PAGES: Pages = Pages::Any;

    fn run(p: CheckruleParams, cx: &mut Cx<'_>) -> Result<Outcome<CheckruleReply>, CmdError> {
        let word = p.check.trim();
        let check = Kind::parse(word).ok_or_else(|| CmdError::input(format!("No check \"{word}\". `checkrules` lists them.")))?;
        let at = level_of(p.level.as_deref())?;
        let after = match p.on.trim().to_ascii_lowercase().as_str() {
            "inherit" => None,
            other => Some(
                ecad_model::naming::words::flag(other)
                    .ok_or_else(|| CmdError::input(format!("`on` is yes, no or inherit, not \"{}\".", p.on.trim())))?,
            ),
        };
        let level = switches(cx.doc, at).ok_or_else(|| {
            CmdError::refused("The project has no standard to hold the company's values: make one first (`standard {\"new\": …}`).")
        })?;
        let before = level.get(&check).copied();
        let changed = before != after;
        let ops = if changed { vec![Op::SetCheckSwitch { at, check, before, after }] } else { Vec::new() };
        let label = match after {
            Some(true) => format!("Turn on check: {}", check.words()),
            Some(false) => format!("Turn off check: {}", check.words()),
            None => format!("Reset check: {}", check.words()),
        };
        Ok(Outcome::edit_then(label, ops, move |doc| CheckruleReply { row: row(doc, check), changed }))
    }
}

/// Ignores one Checks row: it leaves the counts and the release, and stays listed as ignored, with the reason. It comes
/// back by itself when what it reports changes, and never for a new tag, page or place. `back: true` puts it back. One
/// transaction.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct IgnorecheckParams {
    /// The row's `finding`, as `checks` gives it.
    pub finding: Finding,
    /// Why, in one line. Ignoring an ignored row again changes its reason.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    /// true: put the ignored row back.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub back: Option<bool>,
}

/// What `ignorecheck` answers.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct IgnorecheckReply {
    /// Whether the row is ignored now.
    pub ignored: bool,
    /// The reason kept with it.
    pub reason: Option<String>,
    /// Whether anything changed.
    pub changed: bool,
}

impl Reply for IgnorecheckReply {}

/// `ignorecheck`: a Checks row ignored, or put back.
pub enum Ignorecheck {}
impl Request for Ignorecheck {
    const ID: &'static str = "ignorecheck";
    type Params = IgnorecheckParams;
    type Reply = IgnorecheckReply;
}

impl Generic for Ignorecheck {
    const TITLE: &'static str = "Ignore a Check Row";
    const PAGES: Pages = Pages::Any;

    fn run(p: IgnorecheckParams, cx: &mut Cx<'_>) -> Result<Outcome<IgnorecheckReply>, CmdError> {
        let finding = p.finding;
        let words = finding.check.words();
        let before = cx.doc.ignored().get(&finding).cloned();
        if p.back.unwrap_or(false) {
            if p.reason.is_some() {
                return Err(CmdError::input("`back` takes no `reason`."));
            }
            if before.is_none() {
                return Err(CmdError::refused("That row is not ignored. `checks` lists the ignored rows, each with its `finding`."));
            }
            let op = Op::SetIgnore { finding, before, after: None };
            return Ok(Outcome::edit(format!("Put back: {words}"), vec![op], IgnorecheckReply { ignored: false, reason: None, changed: true }));
        }
        let reason = match p.reason.as_deref().map(str::trim).filter(|r| !r.is_empty()) {
            None => None,
            Some(r) => Some(Text::new(r).map_err(|_| CmdError::input(format!("`reason` is one line of at most {MAX_REASON} characters.")))?),
        };
        if before.is_none() && !is_row(cx, &finding) {
            return Err(CmdError::refused("No row of Checks has that `finding`. Take it from the row as `checks` gives it now."));
        }
        let after = Ignore { reason: reason.clone() };
        let changed = before.as_ref() != Some(&after);
        let ops = if changed { vec![Op::SetIgnore { finding, before, after: Some(after) }] } else { Vec::new() };
        let reply = IgnorecheckReply { ignored: true, reason: reason.map(|r| r.to_string()), changed };
        Ok(Outcome::edit_if_any(format!("Ignore: {words}"), ops, reply))
    }
}

/// Whether an open row of Checks is `finding`, from the kept lists.
fn is_row(cx: &mut Cx<'_>, finding: &Finding) -> bool {
    let is = |c: &super::Check| c.kind == finding.check && c.finding() == *finding;
    cx.derived.checks(cx.doc, cx.tolerance).rows().any(is) || cx.derived.reports(cx.doc).checks().iter().any(is)
}
