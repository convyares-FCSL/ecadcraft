//! The rules of command `contcaption` sets or removes the caption
//! of continuation arrows, one `ModifyAid` per arrow whose caption changes; and `setprop {aids}`:
//! a continuation's `name` or `caption`, a location box's `function`,
//! `location`, `panel_temperature` or `style`. `contcaption` is a generic command
//! ([`crate::commands::run`]); its interactive form (select arrows, type the caption) is the engine's.

use std::collections::BTreeSet;

use ecad_model::objects::aid::BoxShows;

use crate::locations::name_place;
use ecad_model::{Aid, AidId, Document, IdAllocator, LocationBox, Op};

use crate::continuations::{self as k, CAPTION_KEY, NAME_KEY, SYMBOL_KEY};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::commands::input::{Bounded, nullable};
use crate::commands::run::{Cx, Generic, Outcome, Reply, Request, Slot, State};
use crate::error::CmdError;

/// Most arrows one `contcaption` names.
pub(crate) const MAX_ARROWS: usize = 2000;

/// The label of a `contcaption` transaction.
pub fn label(caption: Option<&str>) -> String {
    match caption {
        Some(t) => format!("Caption {}", t.replace('\n', " / ")),
        None => "Remove caption".into(),
    }
}

/// A planned `contcaption` call.
#[derive(Debug, Clone)]
pub(crate) struct CaptionPlan {
    /// Empty: every arrow already has the caption.
    pub ops: Vec<Op>,
    /// The caption as stored (`None`: removed).
    pub caption: Option<String>,
    /// How many arrows change, and how many already had it.
    pub changed: usize,
    pub unchanged: usize,
    /// The transaction's label.
    pub label: String,
    pub message: String,
}

/// Plan `contcaption`: `caption` (`None`: remove) on every arrow of `arrows`.
///
/// # Errors
/// No arrow named, a caption the rule refuses, or an object that is not a continuation arrow
/// (named).
pub(crate) fn plan_contcaption(doc: &Document, arrows: &[AidId], caption: Option<&str>) -> Result<CaptionPlan, CmdError> {
    if arrows.is_empty() {
        return Err(CmdError::refused("Name at least one reference arrow in `continuations`."));
    }
    let caption = k::caption_text(caption)?;
    let mut ops = Vec::new();
    let mut seen = BTreeSet::new();
    for c in arrows {
        if !seen.insert(*c) {
            continue;
        }
        // Refuses anything that is not a continuation arrow.
        k::caption_value(doc, *c, caption.as_deref())?;
        ops.extend(caption_op(doc, *c, caption.as_deref())?);
    }
    let (changed, unchanged) = (ops.len(), seen.len() - ops.len());
    let message = match &caption {
        Some(t) => format!("Captioned {changed} arrow{} \"{t}\".", if changed == 1 { "" } else { "s" }),
        None => format!("Removed the caption of {changed} arrow{}.", if changed == 1 { "" } else { "s" }),
    };
    Ok(CaptionPlan { ops, label: label(caption.as_deref()), caption, changed, unchanged, message })
}

/// The `ModifyAid` giving continuation `a` the checked caption `caption`; `None` when it has it.
fn caption_op(doc: &Document, a: AidId, caption: Option<&str>) -> Result<Option<Op>, CmdError> {
    let Some(before @ Aid::Continuation { name, direction, link, .. }) = doc.aids().get(&a) else {
        return Err(CmdError::refused(k::NO_SUCH_ARROW));
    };
    let caption = caption.map(ecad_model::objects::aid::Caption::new).transpose().map_err(|_| CmdError::refused(k::CAPTION_RULE))?;
    let after = Aid::Continuation { name: name.clone(), caption, direction: *direction, link: *link };
    Ok((*before != after).then(|| Op::ModifyAid { id: a, before: before.clone(), after }))
}

/// The `ModifyAid` giving location box `a` the values `edit` leaves; `None` when it is not a box
/// or nothing changes.
pub(crate) fn box_op(doc: &Document, a: AidId, edit: impl FnOnce(&mut LocationBox)) -> Option<Op> {
    let before @ Aid::Box(x) = doc.aids().get(&a)? else { return None };
    let mut after = x.clone();
    edit(&mut after);
    (after != *x).then(|| Op::ModifyAid { id: a, before: before.clone(), after: Aid::Box(after) })
}

/// The refusal of a key a location box does not have.
fn box_keys(key: &str) -> CmdError {
    CmdError::refused(format!(
        "A location box has a `function`, a `location`, a `{}`, a `{}`, a `{}`, a `{}`, a `{}` and a `{}`, not `{key}`.",
        crate::locations::BOX_SHOWS_KEY,
        name_place::CORNER_KEY,
        name_place::SIDE_KEY,
        name_place::DIRECTION_KEY,
        crate::locations::PANEL_TEMPERATURE_KEY,
        crate::locations::BOX_STYLE_KEY
    ))
}

/// The refusal of a key a device's outline does not have.
fn outline_keys(key: &str) -> CmdError {
    CmdError::refused(format!("A device's outline has a `{}`, not `{key}`.", crate::locations::outlines::DEVICE_KEY))
}

/// `setprop {aids, key, value}`, one `ModifyAid` per aid that changes: a
/// continuation's `name` (checked, required) or `caption` (checked; `None` removes it); a location
/// box's `function` or `location` (a tag, as [`crate::locations::commands::locations::plan_box_set`], without its
/// proposals), `shows` (`tag`, `description` or `both`; `None` clears it: the project's), where its name goes
/// ([`name_place`]), `panel_temperature` (−40 to 90 °C; `None` clears it) or `style` (a location style by
/// name or ID; `None` or empty clears it: the project's); a device's outline's `device` (its tag); a single-line
/// feed's `cable` (ID or tag) and `conductors` (`3+N+PE`), a single-line busbar's `name` and `supply`.
///
/// # Errors
/// No aid named, an id that is no aid, a key the aid's kind does not have, or a value the rules
/// refuse.
pub(crate) fn plan_aid_prop(
    doc: &Document, registry: &ecad_model::registry::data::Registry, ids: &mut IdAllocator, aids: &[AidId], key: &str, value: Option<&str>,
) -> Result<Vec<Op>, CmdError> {
    if aids.is_empty() {
        return Err(CmdError::refused("Name at least one reference arrow or location box in `aids`."));
    }
    if let Some(a) = crate::locations::designations::Aspect::of_property(key) {
        if aids.iter().any(|a| matches!(doc.aids().get(a), Some(Aid::Continuation { .. }))) {
            return Err(continuation_keys(key));
        }
        if aids.iter().any(|a| crate::locations::outlines::outline_values(doc, *a).is_some()) {
            return Err(outline_keys(key));
        }
        return Ok(crate::locations::commands::locations::plan_box_set(doc, ids, aids, a, value)?.ops);
    }
    let mut ops = Vec::new();
    let mut seen = BTreeSet::new();
    for a in aids.iter().filter(|a| seen.insert(**a)) {
        match doc.aids().get(a) {
            Some(Aid::SingleLine(is)) => {
                ops.extend(crate::single_line::commands::plan_prop(doc, *a, is, key, value)?);
                continue;
            }
            None | Some(Aid::Cloud(_) | Aid::Overview(_)) => return Err(CmdError::refused("That is not a reference arrow or a location box.")),
            Some(Aid::Box(_)) if key == crate::locations::BOX_SHOWS_KEY => {
                let shows = value.map(str::trim).filter(|v| !v.is_empty());
                let shows = shows
                    .map(|v| <BoxShows as ecad_model::Word>::parse(v).ok_or(CmdError::refused("A box shows its `tag`, its `description` or `both`.")))
                    .transpose()?;
                ops.extend(box_op(doc, *a, |b| b.shows = shows));
                continue;
            }
            Some(Aid::Box(b)) if name_place::is_key(key) => {
                let label = name_place::changed(b.label, key, value)?;
                ops.extend(box_op(doc, *a, |b| b.label = label));
                continue;
            }
            Some(Aid::Box(_)) if key == crate::locations::PANEL_TEMPERATURE_KEY => {
                let temp = value.filter(|v| !v.trim().is_empty()).map(crate::circuits::commands::panel_temperature).transpose()?;
                ops.extend(box_op(doc, *a, |b| b.panel_temperature = temp));
                continue;
            }
            Some(Aid::Box(_)) if key == crate::locations::BOX_STYLE_KEY => {
                let style = value.map(str::trim).filter(|v| !v.is_empty());
                let style = style
                    .map(|v| {
                        registry
                            .catalogue(ecad_model::StyleCatalogue::Location)
                            .ok_or(CmdError::refused("No location styles."))
                            .and_then(|cat| crate::styles::find(doc, cat, v))
                    })
                    .transpose()?;
                ops.extend(box_op(doc, *a, |b| b.style = style));
                continue;
            }
            Some(Aid::Box(_)) => return Err(box_keys(key)),
            Some(Aid::Outline(_)) if key == crate::locations::outlines::DEVICE_KEY => {
                let tag = value.map(str::trim).filter(|v| !v.is_empty()).ok_or(CmdError::refused("An outline goes round a device: name one."))?;
                let device = crate::locations::outlines::device_named(doc, None, Some(tag))?;
                ops.extend(crate::locations::outlines::device_op(doc, *a, device));
                continue;
            }
            Some(Aid::Outline(_)) => return Err(outline_keys(key)),
            Some(Aid::Continuation { .. }) => {}
        }
        match key {
            CAPTION_KEY => {
                let caption = k::caption_value(doc, *a, value)?;
                ops.extend(caption_op(doc, *a, caption.as_deref())?);
            }
            NAME_KEY => {
                let v = value.ok_or(CmdError::refused("A reference arrow needs a name."))?;
                let Some(before @ Aid::Continuation { caption, direction, link, .. }) = doc.aids().get(a) else {
                    return Err(CmdError::refused(k::NO_SUCH_ARROW));
                };
                let Aid::Continuation { name, .. } = crate::wires::continuation_aid(v, None)? else { continue };
                let after = Aid::Continuation { name, caption: caption.clone(), direction: *direction, link: *link };
                if *before != after {
                    ops.push(Op::ModifyAid { id: *a, before: before.clone(), after });
                }
            }
            SYMBOL_KEY => {
                let v = value.ok_or(CmdError::refused("Name the arrow's symbol."))?;
                ops.extend(k::switch_ops(doc, ids, *a, k::arrow_symbol(doc, v)?)?);
            }
            k::DIRECTION_KEY => {
                ops.extend(crate::references::commands::change::turn_arrow(doc, *a, crate::references::commands::change::direction_typed(value)?)?)
            }
            crate::references::commands::change::LINK_KEY => {
                if aids.len() > 1 && value.is_some_and(|v| !v.trim().is_empty() && !v.trim().eq_ignore_ascii_case("none")) {
                    return Err(CmdError::refused("Link one reference at a time."));
                }
                // The two ends of one link, both named: each is parted once.
                for op in crate::references::commands::change::link_arrow(doc, *a, value)? {
                    if !ops.contains(&op) {
                        ops.push(op);
                    }
                }
            }
            crate::references::commands::change::DESCRIPTION_KEY => {
                for (rep, _) in doc.representations_of(ecad_model::Subject::Aid(*a)) {
                    ops.extend(crate::references::commands::change::describe_op(doc, rep, value)?);
                }
            }
            _ => return Err(continuation_keys(key)),
        }
    }
    Ok(ops)
}

/// The refusal of a key a continuation does not have.
fn continuation_keys(key: &str) -> CmdError {
    use crate::references::commands::change::{DESCRIPTION_KEY, LINK_KEY};
    CmdError::refused(format!(
        "A reference arrow has a `{NAME_KEY}`, a `{CAPTION_KEY}`, a `{}`, a `{LINK_KEY}`, a `{DESCRIPTION_KEY}` and a `{SYMBOL_KEY}`, not `{key}`.",
        k::DIRECTION_KEY
    ))
}

// ---------------------------------------------------------------------------------------------
// The commands (generic: crate::commands::run)

/// Sets the continuation arrows' caption ("TO CONTROL SUPPLY"), or removes it with null. One transaction.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ContcaptionParams {
    /// The continuation arrows (1 to 2000).
    pub continuations: Bounded<AidId, 0, MAX_ARROWS>,
    /// The caption, or null to remove it.
    #[serde(deserialize_with = "nullable")]
    #[schemars(required, with = "crate::commands::input::OrNull<String>")]
    pub caption: Option<Option<String>>,
}

/// What `contcaption` answers.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq, Eq)]
pub struct ContcaptionReply {
    /// How many arrows changed.
    pub changed: usize,
    /// How many already had the caption.
    pub unchanged: usize,
    /// The caption as stored (null: removed).
    pub caption: Option<String>,
    /// What it did, in words.
    pub message: String,
}
impl Reply for ContcaptionReply {}

/// `contcaption`.
pub enum Contcaption {}
impl Request for Contcaption {
    const ID: &'static str = "contcaption";
    type Params = ContcaptionParams;
    type Reply = ContcaptionReply;
}

impl Generic for Contcaption {
    const TITLE: &'static str = "Caption References";
    const STATE: State = State::LastCaption;

    fn check(p: &ContcaptionParams, _registry: &ecad_model::registry::data::Registry) -> Result<(), CmdError> {
        match p.caption {
            Some(_) => Ok(()),
            None => Err(CmdError::input("`caption` (text, or null) is required")),
        }
    }

    fn run(p: ContcaptionParams, cx: &mut Cx<'_>) -> Result<Outcome<ContcaptionReply>, CmdError> {
        let caption = p.caption.ok_or(CmdError::input("`caption` (text, or null) is required"))?;
        let plan = plan_contcaption(cx.doc, &p.continuations.0, caption.as_deref())?;
        let answer =
            ContcaptionReply { changed: plan.changed, unchanged: plan.unchanged, caption: plan.caption.clone(), message: plan.message.clone() };
        if let (Some(t), Slot::LastCaption(last)) = (plan.caption, &mut cx.state) {
            **last = Some(t);
        }
        Ok(Outcome::edit_if_any(plan.label, plan.ops, answer).echo(Some(plan.message)))
    }
}
