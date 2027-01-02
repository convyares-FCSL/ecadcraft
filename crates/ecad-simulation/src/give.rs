//! `givekind`: what a device does in a circuit, stored in the project: with its symbol, with the device, or with its part.
//!
//! # Semantics
//! - It is given in the form of a kind in the setup of a trial ([`super::setup::kinds`]), so that one that was tried is stored as it is.
//! - **A symbol** says all of it, for every device drawn with it: its placed copies are updated in the same step.
//! - **A device and a part** say a kind and figures. Their points and contacts are those of the symbol, so a form with some is refused.
//! - A figure that the type of the device has a field for is typed there, and nowhere else.
//! - When that changes what a timer does, its delayed contacts and its coil are drawn anew in the same step
//!   ([`ecad_electrical::devices::commands::timer::redrawn`]).
//! - One that does not fit its symbol is stored and told in [`GivekindReply::wrong`]: the device is grey until the two fit.
//!
//! Excluded: kinds for a trial alone, which stay in its setup.

use std::borrow::Cow;

use ecad_electrical::CmdError;
use ecad_electrical::commands::run::{Cx, Generic, Outcome, Reply, Request};
use ecad_electrical::devices::tags::{rep_definition, tag_words};
use ecad_electrical::symbols::catalogue::of_definition;
use ecad_electrical::symbols::commands::plan_says;
use ecad_model::objects::behaviour::{Behaviour, Figures, Said, SaidFunction};
use ecad_model::objects::devices::Protection;
use ecad_model::{Definition, DefinitionId, DeviceId, DeviceType, Document, Op, Subject, Word};
use schemars::{JsonSchema, Schema, SchemaGenerator};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use super::kinds::definition_name;
use super::script::Wrong;
use super::setup::kinds::stored::said_over;
use super::setup::kinds::{FunctionKind, GivenKind, Of, form_schema, read_form, read_said};

/// A kind as it is given: `{"is": "timer", "coil": ["A1", "A2"], "timing": "on_delay", "time_ms": 5000}`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct GivenForm(Map<String, Value>);

impl GivenForm {
    /// The form of `kind`, without what it is for.
    pub fn of(kind: &GivenKind) -> GivenForm {
        let Value::Object(mut form) = kind.to_value() else { return GivenForm(Map::new()) };
        for word in ["symbol", "device", "id"] {
            form.remove(word);
        }
        GivenForm(form)
    }
}

impl JsonSchema for GivenForm {
    fn schema_name() -> Cow<'static, str> {
        "Kind".into()
    }

    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        form_schema()
    }
}

/// Says what a device does in a circuit and stores it in the project, so that every trial knows it: with its symbol, for every device drawn with
/// that, or with one device or its part. Use it when `simulate` answers something in `kinds`: show the proposal to your person, complete it, and
/// give it here. One undo takes it back.
///
/// A **symbol** says its kind, what its points are for, its contacts and its figures; every placed copy is updated. A built-in symbol says it itself. A **device** says a kind and figures alone, as the time of one timer or what one motor breaker is set to; what it leaves
/// out is as its part says it, and then as its symbol does. With `part` the device's main part says it.
/// A kind for one trial alone goes in `kinds` of the `setup` of `simulate`, which stores nothing.
///
/// Example: `{"symbol": "safety_relay_31", "kind": {"is": "safety_relay", "supply": ["A1", "A2"], "channels": [["S11", "S12"], ["S21", "S22"]],
/// "reset": ["S12", "S34"], "ways": [{"pole": "no", "points": ["13", "14"]}]}}`, or `{"device": "-K3", "kind": {"is": "timer", "timing": "on_delay", "time_ms": 8000}}`.
#[derive(Serialize, Deserialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
pub struct GivekindParams {
    /// A symbol of the project, by its key or its name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub symbol: Option<String>,
    /// One device, as `-K3`. One of the two is given.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device: Option<DeviceId>,
    /// With `device`: its main part says it, and not the device itself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub part: Option<bool>,
    /// What it is, in the form of `kinds` in the setup of `simulate`, with points by their labels. A device can leave out `is` and say figures
    /// alone. Left out: what was said there goes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<GivenForm>,
}

/// What was stored.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct GivekindReply {
    /// The symbol or the device it is for.
    pub of: String,
    /// The kind that holds there now, and nothing where none is known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub is: Option<String>,
    /// The new version of the symbol.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub symbol: Option<DefinitionId>,
    /// How many placed copies of the symbol were updated.
    pub updated: usize,
    /// What a device lacks to be of its kind. It is grey in a trial until that is right.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub wrong: Vec<String>,
}
impl Reply for GivekindReply {}

/// `givekind`: store what a device does in a circuit.
pub enum Givekind {}
impl Request for Givekind {
    const ID: &'static str = "givekind";
    type Params = GivekindParams;
    type Reply = GivekindReply;
}

impl Generic for Givekind {
    const TITLE: &'static str = "Give a Kind";

    fn run(p: GivekindParams, cx: &mut Cx<'_>) -> Result<Outcome<GivekindReply>, CmdError> {
        match (p.symbol, p.device) {
            (Some(_), None) if p.part.is_some() => Err(CmdError::input("`part` goes with `device`.")),
            (Some(symbol), None) => of_symbol(cx, &symbol, p.kind),
            (None, Some(device)) => of_device(cx, device, p.part.unwrap_or(false), p.kind),
            (Some(_), Some(_)) | (None, None) => Err(CmdError::input("Give `symbol` or `device`, one of the two.")),
        }
    }
}

fn refused(wrong: &[Wrong]) -> CmdError {
    CmdError::input(format!("Nothing was stored: {}.", wrong.iter().map(|w| w.sentence().to_string()).collect::<Vec<_>>().join("; ")))
}

/// The one symbol that is not built in and is called `name`: its newest version.
fn symbol_called(doc: &Document, name: &str) -> Result<DefinitionId, CmdError> {
    let is_called = |d: &Definition| of_definition(d).is_none() && definition_name(d).eq_ignore_ascii_case(name.trim());
    let mut found: Vec<(Option<DefinitionId>, u64, DefinitionId)> = Vec::new();
    for (id, d) in doc.definitions().iter().filter(|(_, d)| is_called(d)) {
        let version = ecad_electrical::symbols::project::Version::of(*id, d);
        found.push((version.as_ref().map(|v| v.lineage), version.map_or(0, |v| v.seq), *id));
    }
    found.sort_unstable();
    match (found.first(), found.last()) {
        (Some(first), Some(last)) if first.0 == last.0 && (first.0.is_some() || found.len() == 1) => Ok(last.2),
        (Some(_), _) => Err(CmdError::input(format!("Several symbols are called {name}. Give each a key of its own."))),
        (None, _) => {
            Err(CmdError::not_found("symbol", format!("No symbol of the project is called {name}. A built-in symbol says itself what it does.")))
        }
    }
}

fn of_symbol(cx: &mut Cx<'_>, name: &str, kind: Option<GivenForm>) -> Result<Outcome<GivekindReply>, CmdError> {
    let edited = symbol_called(cx.doc, name)?;
    let d = cx.doc.definitions().get(&edited).ok_or_else(|| CmdError::not_found("symbol", format!("No symbol is called {name}.")))?;
    let behaviour = match kind {
        None => Behaviour::default(),
        Some(form) => {
            let form = read_form(&Of::Symbol(name.to_string()), form.0).map_err(|wrong| refused(&wrong))?;
            form.to_stored(d).map_err(|wrong| refused(&wrong))?
        }
    };
    let is = behaviour.main.kind.map(|is| is.word().to_string());
    let plan = plan_says(cx.doc, cx.ids, edited, |d| {
        *d.behaviour = behaviour;
        let figures = std::mem::take(&mut d.behaviour.main.figures);
        d.behaviour.main.figures = put(figures, &mut d.device_type);
    })?;
    let reply = GivekindReply { of: definition_name(d), is, symbol: Some(plan.id), updated: plan.updated, wrong: Vec::new() };
    Ok(Outcome::edit_then(format!("Give {} a kind", reply.of), plan.ops, move |_| reply))
}

/// Puts what `t` has a field for into it: what is left stands beside it.
fn put(mut figures: Figures, t: &mut DeviceType) -> Figures {
    if let DeviceType::Protection(p) = t
        && (p.dial_range().is_some() || matches!(p, Protection::Overload(_)))
    {
        // It is set to that on its dial, and made for a range.
        figures.dial_amps = figures.rated_amps.take().or(figures.dial_amps);
    }
    figures.type_into(t)
}

fn of_device(cx: &mut Cx<'_>, id: DeviceId, on_part: bool, kind: Option<GivenForm>) -> Result<Outcome<GivekindReply>, CmdError> {
    let old = cx.doc.devices().get(&id).ok_or_else(|| CmdError::not_found("device", "That device is not in the project."))?;
    let name = tag_words(cx.doc, id);
    if matches!(old.device_type, DeviceType::PlcSlot(_) | DeviceType::PlcNode(_)) {
        return Err(CmdError::input(format!("{name} is of a PLC: what it is is known from its slot.")));
    }
    let symbol = symbol_of(cx.doc, id).cloned().unwrap_or_default();
    let mut new = old.clone();
    let mut said = match kind {
        None => Said::default(),
        Some(form) => {
            let has_kind = form.0.contains_key("is");
            let now = kind_now(&symbol, old).unwrap_or(FunctionKind::Passthrough);
            let form = read_said(&Of::Device(name.as_str().into()), form.0, now).map_err(|wrong| refused(&wrong))?;
            as_said(&form, has_kind, &symbol)?
        }
    };
    if on_part {
        let part =
            new.main.as_mut().ok_or_else(|| CmdError::input(format!("{name} has no part yet. Choose one, or say it of the device itself.")))?;
        part.behaviour = (!said.is_empty()).then(|| Box::new(said));
    } else {
        // Where its contacts are closed is said apart from its kind, and stays.
        said.main.closed_in = old.behaviour.as_ref().map(|b| b.main.closed_in.clone()).unwrap_or_default();
        said.main.figures = put(std::mem::take(&mut said.main.figures), &mut new.device_type);
        if let Some(why) = said.problem_on(&new.device_type) {
            return Err(CmdError::input(format!("Nothing was stored: {why}.")));
        }
        new.behaviour = (!said.is_empty()).then(|| Box::new(said));
    }
    if new == *old {
        return Err(CmdError::refused("Nothing changed."));
    }
    let is = kind_now(&symbol, &new);
    let whole = whole_of(&symbol, &new);
    // The labels are of no matter here: it is asked what is missing.
    let form = GivenKind::of_stored(&Of::Device(name.as_str().into()), &whole, &|key| key.to_string());
    let wrong = form.map(|form| form.wrong().iter().map(|w| w.sentence().to_string()).collect()).unwrap_or_default();
    let reply = GivekindReply { of: name.clone(), is: is.map(|is| is.word().to_string()), wrong, ..GivekindReply::default() };
    // Its delayed contacts are drawn for what its timer does now.
    let drawn = ecad_electrical::devices::commands::timer::redrawn(cx.doc, cx.ids, id, &new)?;
    let mut ops = vec![Op::ModifyDevice { id, before: old.clone(), after: new }];
    ops.extend(drawn);
    Ok(Outcome::edit_then(format!("Give {name} a kind"), ops, move |_| reply))
}

/// What the symbol that `c` is drawn with says: of several the one that says a kind.
pub(crate) fn symbol_of(doc: &Document, c: DeviceId) -> Option<&Behaviour> {
    let says = |(_, r)| rep_definition(doc, r).map(|(d, _)| &*d.behaviour);
    let mut all = doc.representations_of(Subject::Device(c)).filter_map(says);
    let first = all.next()?;
    Some(std::iter::once(first).chain(all).find(|b| b.main.kind.is_some()).unwrap_or(first))
}

/// All that is said of `device`, whose symbol says `symbol`.
fn whole_of(symbol: &Behaviour, device: &ecad_model::Device) -> Behaviour {
    let part = device.main.as_ref().and_then(|line| line.behaviour.as_deref()).cloned().unwrap_or_default();
    let mut whole = said_over(symbol, &device.behaviour.as_deref().map_or_else(|| part.clone(), |own| own.over(&part)));
    whole.main.figures = Figures::typed_as(&device.device_type).over(&whole.main.figures);
    whole
}

fn kind_now(symbol: &Behaviour, device: &ecad_model::Device) -> Option<FunctionKind> {
    whole_of(symbol, device).main.kind
}

/// `form` as a device says it, each further function by the key that `symbol` has for it.
fn as_said(form: &GivenKind, has_kind: bool, symbol: &Behaviour) -> Result<Said, CmdError> {
    if form.functions().any(|f| !f.ways.is_empty() || f.groups().next().is_some()) {
        return Err(CmdError::input(
            "Nothing was stored: a device says its kind and figures alone, as its points and contacts are its symbol's. Give those with `symbol`, or for one trial in `kinds` of its `setup`.",
        ));
    }
    let mut said =
        Said { main: SaidFunction { kind: has_kind.then_some(form.is), figures: form.figures(), closed_in: Default::default() }, ..Said::default() };
    for also in &form.also {
        let is_free = |key: &ecad_model::objects::behaviour::FunctionKey| !said.further.contains_key(key);
        let key = symbol.further.iter().find(|(key, f)| f.kind == Some(also.is) && is_free(key)).map(|(key, _)| key.clone());
        let key = key.ok_or_else(|| CmdError::input(format!("Nothing was stored: its symbol has no {} in it.", also.is.name().to_lowercase())))?;
        said.further.insert(key, SaidFunction { figures: also.figures(), ..SaidFunction::default() });
    }
    Ok(said)
}
