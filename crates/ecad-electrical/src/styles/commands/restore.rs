//! The rules of the command `restoredefaults`: the project's own values of many defaults, and of the settings that are no
//! default, taken off together, so that the standard's values show. **Restore this page's defaults** in Settings runs it with
//! what its page holds; a dry run says first what it would change.
//!
//! # Semantics
//! A default's value goes as `setdefault` with `reset` takes it off. Tags are written again where the tag style changes, as
//! `projectprops` does. Everything is one transaction.
//!
//! What a person typed as content is not here: the project's details, what a letter stands for, parts, and the styles and
//! types made for the project.

use std::collections::BTreeMap;

use ecad_model::look::TextKind;
use ecad_model::objects::styles::StyleLayer;
use ecad_model::registry::{Entry, Level, ProjectSource, Scope, data::Registry};
use ecad_model::{Document, ObjectRef, Op, ProjectSettings, StyleCatalogue, Word};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::defaults::{level_refused, write_setting};
use crate::commands::request::{Reply, Request};
use crate::commands::run::{Cx, Generic, Outcome, Pages};
use crate::error::CmdError;

/// The fields of a text style that the table of the kinds of text sets.
const TEXT_FIELDS: [&str; 3] = ["font", "height", "weight"];

ecad_model::word_enum! {
    /// A setting of the project that is no default of the registry.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
    pub enum OwnSetting {
        /// The size of a new sheet, and its columns and rows.
        Sheet,
        /// Where contact tables go.
        ContactTable,
        /// Whether a potential or a wire has a number.
        WireNumbers,
        /// The revision scheme; it stays once a revision is issued.
        RevisionScheme,
        /// Provisional tags until Finalise.
        ProvisionalTags,
        /// The tag letters of the symbols, of a busbar and of a cable.
        TagLetters,
        /// Positions of a jumper bar and markers of a card.
        StripSizes,
        /// Font, height and weight of the kinds of text.
        TextKinds,
        /// Which checks run.
        Checks,
        /// Which fields must be filled in.
        RequiredFields,
    }
}

/// Takes the project's own values off many defaults and settings at once, so that the standard's values show. One
/// transaction. The answer says each value that changed, as it was and as it is.
#[derive(Serialize, Deserialize, JsonSchema, Default, Debug, Clone, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct RestoredefaultsParams {
    /// Defaults, by their keys (see `defaults`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub keys: Vec<String>,
    /// Settings of the project that are no default.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub settings: Vec<OwnSetting>,
}

/// A value that changed.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq, Eq)]
pub struct Restored {
    /// A default's key, or the setting's word, with what of it changed after a dot (`tag_letters.coil`,
    /// `text_kinds.tag.height`, `checks.<check>`).
    pub what: String,
    /// The value before (empty: none).
    pub was: String,
    /// The value now (empty: none).
    pub now: String,
}

/// What `restoredefaults` did.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct RestoredefaultsReply {
    /// False when the project had no value of its own among them.
    pub changed: bool,
    /// Each value that reads otherwise now.
    pub restored: Vec<Restored>,
}
impl Reply for RestoredefaultsReply {}

/// `restoredefaults`: the project's own values taken off many defaults and settings.
pub enum Restoredefaults {}
impl Request for Restoredefaults {
    const ID: &'static str = "restoredefaults";
    type Params = RestoredefaultsParams;
    type Reply = RestoredefaultsReply;
}

impl Generic for Restoredefaults {
    const TITLE: &'static str = "Restore Defaults";
    const PAGES: Pages = Pages::ReadAnywhere;

    fn run(p: RestoredefaultsParams, cx: &mut Cx<'_>) -> Result<Outcome<RestoredefaultsReply>, CmdError> {
        let registry = cx.registry;
        let entries = p
            .keys
            .iter()
            .map(|k| {
                let entry = registry.find(k.trim()).ok_or_else(|| CmdError::not_found("default", format!("No default \"{}\".", k.trim())))?;
                if entry.allows(Level::Project) { Ok(entry) } else { Err(CmdError::refused(level_refused(entry, Level::Project))) }
            })
            .collect::<Result<Vec<_>, _>>()?;
        let ops = ops(cx.doc, registry, &entries, &p.settings)?;
        let changed = !ops.is_empty();
        let before = values(cx.doc, registry, &entries, &p.settings);
        Ok(Outcome::edit_then("Restore defaults", ops, move |doc| {
            let mut now: BTreeMap<String, String> = values(doc, registry, &entries, &p.settings).into_iter().collect();
            let restored = before
                .into_iter()
                .map(|(what, was)| Restored { now: now.remove(&what).unwrap_or_default(), what, was })
                .filter(|r| r.was != r.now)
                .collect();
            RestoredefaultsReply { changed, restored }
        }))
    }
}

/// The ops that take the project's values off `entries` and `own`.
fn ops(doc: &Document, registry: &'static Registry, entries: &[&'static Entry], own: &[OwnSetting]) -> Result<Vec<Op>, CmdError> {
    let mut ops = Vec::new();
    let mut settings = doc.settings().clone();
    // The tags are written again in the style the project then has.
    let style = [&crate::defaults::print::TAG_DASH, &crate::defaults::print::TAG_CASE].map(|e| {
        let chosen = entries.iter().any(|x| x.key == e.key) && doc.display().contains_key(e.key);
        chosen.then(|| without_project(doc, e))
    });
    let [dash, case] = style;
    let (tags, _) = crate::pages::commands::sheets::tag_style_ops(
        doc,
        dash.and_then(|w| ecad_model::naming::words::flag(&w)),
        case.and_then(|w| ecad_model::naming::tag::Case::parse(&w)),
    )?;
    ops.extend(tags.into_iter().filter(|op| !matches!(op, Op::SetProperty { object: ObjectRef::Project, .. })));
    for entry in entries {
        match entry.project {
            ProjectSource::Property => take_off(doc, entry.key, &mut ops),
            ProjectSource::Settings(_) => write_setting(entry, &mut settings, None)?,
        }
    }
    let clean = ProjectSettings::default();
    for setting in own {
        match setting {
            OwnSetting::Sheet => settings.sheet = None,
            OwnSetting::ContactTable => settings.contact_mirror = clean.contact_mirror,
            OwnSetting::WireNumbers => settings.wiring.number_by = clean.wiring.number_by,
            OwnSetting::RevisionScheme => {
                // A scheme that is fixed stays.
                let scheme = ecad_model::RevScheme::default();
                ops.extend(crate::pages::commands::sheets::rev_scheme_op(doc, &mut [], &scheme).unwrap_or_default());
            }
            OwnSetting::ProvisionalTags => take_off(doc, ecad_model::naming::tag::PROVISIONAL_SETTING, &mut ops),
            OwnSetting::TagLetters => {
                for starter in crate::symbols::catalogue::STARTERS.iter() {
                    crate::devices::set_symbol_prefix(&mut settings, starter.symbol(), None);
                }
                (settings.busbar_prefix, settings.cable_prefix) = (None, None);
            }
            OwnSetting::StripSizes => (settings.strips.bar_length, settings.strips.marker_card) = (None, None),
            OwnSetting::TextKinds => {
                settings.wiring.label_height = None;
                text_kinds(doc, registry, &mut ops)?;
            }
            OwnSetting::Checks => settings.checks.clear(),
            OwnSetting::RequiredFields => settings.fields.retain(|_, rule| {
                rule.required = None;
                !rule.is_empty()
            }),
        }
    }
    if settings != *doc.settings() {
        ops.push(Op::SetProjectSettings { before: doc.settings().clone(), after: settings });
    }
    Ok(ops)
}

/// Take the project's property `key` off.
fn take_off(doc: &Document, key: &str, ops: &mut Vec<Op>) {
    if let Some(before) = doc.display().get(key) {
        ops.push(Op::SetProperty { object: ObjectRef::Project, key: key.to_string(), before: Some(before.clone()), after: None });
    }
}

/// The value `entry` has without the project's own.
fn without_project(doc: &Document, entry: &Entry) -> String {
    use ecad_model::registry::{Resolved, Source, chain};
    chain(doc, entry, Scope::project())
        .into_iter()
        .rev()
        .find_map(|(from, value)| value.filter(|_| from != Source::Project).map(|value| Resolved { value, from }.text()))
        .unwrap_or_default()
}

/// Take what the project sets of the built-in style of each kind of text off; its name and colour stay.
fn text_kinds(doc: &Document, registry: &'static Registry, ops: &mut Vec<Op>) -> Result<(), CmdError> {
    let Some(cat) = registry.catalogue(StyleCatalogue::Text) else { return Ok(()) };
    let none = TEXT_FIELDS.map(|f| (f.to_string(), None));
    for kind in TextKind::ALL {
        let id = kind.builtin_style();
        let Some(before) = ecad_model::objects::styles::record(doc, StyleLayer::Project, StyleCatalogue::Text, &id).cloned() else { continue };
        let record = crate::styles::with_fields(cat, Some(&before), None, &none)?;
        let after = (record.name.is_some() || !record.body.is_empty()).then_some(record);
        if after.as_ref() != Some(&before) {
            ops.push(Op::SetStyle { layer: StyleLayer::Project, catalogue: StyleCatalogue::Text, id, before: Some(before), after });
        }
    }
    Ok(())
}

/// What `entries` and `own` read in `doc`, each under its name ([`Restored::what`]).
fn values(doc: &Document, registry: &'static Registry, entries: &[&'static Entry], own: &[OwnSetting]) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> =
        entries.iter().map(|e| (e.key.to_string(), ecad_model::registry::resolve(doc, e, Scope::project()).text())).collect();
    let settings = doc.settings();
    for setting in own {
        let name = setting.word();
        let mut add = |of: &str, value: String| {
            out.push((if of.is_empty() { name.to_string() } else { format!("{name}.{of}") }, value));
        };
        let yes = |on: bool| ecad_model::naming::words::flag_word(on).to_string();
        let count = |n: Option<u32>| n.map(|n| n.to_string()).unwrap_or_default();
        match setting {
            OwnSetting::Sheet => add("", settings.sheet().text()),
            OwnSetting::ContactTable => add("", settings.contact_mirror.word().to_string()),
            OwnSetting::WireNumbers => add("", settings.wiring.number_by.word().to_string()),
            OwnSetting::RevisionScheme => add("", doc.project().rev_scheme.example()),
            OwnSetting::ProvisionalTags => add("", yes(ecad_model::naming::numbering::provisional_on(doc))),
            OwnSetting::TagLetters => {
                for (symbol, prefix) in crate::devices::commands::devices::prefixes(doc) {
                    add(&symbol, prefix);
                }
            }
            OwnSetting::StripSizes => {
                add("bar_length", count(settings.strips.bar_length));
                add("marker_card", count(settings.strips.marker_card));
            }
            OwnSetting::TextKinds => {
                let Some(cat) = registry.catalogue(StyleCatalogue::Text) else { continue };
                for kind in TextKind::ALL {
                    for field in TEXT_FIELDS {
                        let value = ecad_model::registry::styles::field_of(doc, cat, &kind.builtin_style(), field, None);
                        add(&format!("{}.{field}", kind.word()), value.map(|v| v.text()).unwrap_or_default());
                    }
                }
            }
            OwnSetting::Checks => {
                let standard = doc.standard().map(|s| &s.checks);
                for check in ecad_model::objects::checks::CheckKind::ALL {
                    add(check.name(), yes(ecad_model::objects::checks::check_on(standard, &settings.checks, check).0));
                }
            }
            OwnSetting::RequiredFields => {
                let standard = doc.standard().map(|s| &s.fields);
                for field in ecad_model::objects::fields::FieldId::ALL {
                    add(field.word(), yes(ecad_model::objects::fields::required(standard, &settings.fields, field).0));
                }
            }
        }
    }
    out
}
