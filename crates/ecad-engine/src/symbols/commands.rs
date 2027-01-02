//! The commands of the symbol builder: `symbolnew`, `symboledit`,
//! `symbolimpact` (read only), `symbolupdate` and `makesymbol`, and `place` of a project symbol.
//!
//! Every write is one transaction, committed through [`crate::Project::apply_edit`]; nothing here opens a
//! dialog.
//!
//! Each command is a thin shim: its params are typed, the rules in
//! [`ecad_electrical::symbols::commands`] (content, impact, updates, promotion) decide, and the shim
//! finds the selection on the page, commits the ops and answers with the version written.
//!
//! Not here: the builder's drawing, drafts and the review drawer; "update available" in
//! Properties and Devices.

use ecad_canvas::doc::Handle;
use ecad_canvas::{CommandSpec, Session};
use ecad_electrical::CmdError;
use ecad_electrical::symbols::commands::not_plain;
use ecad_electrical::symbols::commands::{self as rules, MakeAt};
use ecad_model::geometry::units::Radians;
use ecad_model::{DeviceId, Placement};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::commands::input::{Command, Typed};
use crate::commands::{MAX_HANDLES, in_project, plain_style};
use crate::project::Mapped;
use ecad_electrical::commands::input::{Bounded, Point};
use ecad_electrical::commands::run::{Reply, Request};
use ecad_electrical::symbols;

/// The commands of this module with a typed input.
pub(crate) const TYPED: &[Typed] = &[Typed::of::<Makesymbol>()];

/// The commands this module adds (registered in [`crate::commands::specs`]).
pub(crate) fn specs() -> Vec<CommandSpec> {
    vec![CommandSpec::new(Makesymbol::ID, "Make Symbol", crate::commands::input::typed::<Makesymbol>).noundo()]
}

// ---------------------------------------------------------------- content

use ecad_electrical::symbols::builder::{Bridges, ContentFields, Points, Record, Shapes, Slots, with_letter_words};

// ---------------------------------------------------------------- make symbol

/// A symbol from plain geometry (`handles`, default the selection), or a drawn component promoted (`device`),
/// keeping its IDs.
#[derive(Serialize, Deserialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
pub struct MakeParams {
    /// The shapes to make it of (hex handles; default: the selection).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub handles: Option<Bounded<String, 0, { MAX_HANDLES }>>,
    /// A drawn component to promote instead.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device: Option<DeviceId>,
    /// The symbol's name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Its key.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
    /// The drawing as edited in the builder, in the symbol's frame (points and slots then in that
    /// frame too; default: the page geometry).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub graphics: Option<Shapes>,
    /// Its connection points (page points, unless `graphics` is given).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub points: Option<Points>,
    /// Where its device texts go (page points, unless `graphics` is given).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slots: Option<Slots>,
    /// Its defaults.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub defaults: Option<std::collections::BTreeMap<String, String>>,
    /// Groups of point keys bridged inside the device.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bridges: Option<Bridges>,
    /// What it does in a circuit, as in `symbolnew`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub behaviour: Option<Record>,
    /// How it draws itself, as in `symbolnew`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub smart: Option<Record>,
    /// How its device stands on a panel, as in `symbolnew`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub panel: Option<Record>,
    /// Which drawing it is made for, as in `symbolnew`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub drawn_for: Option<ecad_model::DrawnFor>,
    /// What its tag prefix stands for in the project's words, for every symbol with that letter (`Contactors and relays`;
    /// blank: nothing).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub letter_words: Option<String>,
    /// Replace the drawing with the new symbol (default true).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub replace: Option<bool>,
    /// The page point of the symbol's origin (default: the drawing's centre on the point grid).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<Point>,
}

/// The device a made symbol is drawn as: the promoted component, or the new device placed.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq, Eq)]
pub struct MadeDevice {
    /// The device.
    pub device: DeviceId,
    /// Its symbol.
    pub representation: ecad_model::RepresentationId,
    /// Its tag (only for a device placed).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tag: Option<String>,
}

/// What `makesymbol` answers: the version written, and the device drawn with it when there is one.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq, Eq)]
pub struct MakesymbolReply {
    /// The version written.
    #[serde(flatten)]
    pub version: rules::SymbolVersion,
    /// The device drawn with it.
    #[serde(flatten)]
    pub device: Option<MadeDevice>,
}
impl Reply for MakesymbolReply {}

/// `makesymbol`.
pub enum Makesymbol {}
impl Request for Makesymbol {
    const ID: &'static str = "makesymbol";
    type Params = MakeParams;
    type Reply = MakesymbolReply;
}

impl Command for Makesymbol {
    fn run(p: MakeParams, s: &mut Session) -> Result<MakesymbolReply, CmdError> {
        // A promoted component's drawing is its own; the selection is not read.
        let hs: Vec<Handle> = match (&p.device, p.handles) {
            (Some(_), _) => Vec::new(),
            (None, None) => s.selection(),
            (None, Some(b)) => {
                b.0.iter()
                    .map(|h| Handle::parse_hex(h).ok_or_else(|| CmdError::input(format!("`{}` is not a valid handle", json!(h)))))
                    .collect::<Result<_, _>>()?
            }
        };
        let fields = ContentFields {
            name: p.name,
            key: p.key,
            graphics: p.graphics,
            points: p.points,
            slots: p.slots,
            defaults: p.defaults,
            bridges: p.bridges,
            states: None,
            behaviour: p.behaviour,
            smart: p.smart,
            panel: p.panel,
            drawn_for: p.drawn_for,
        };
        let content = fields.content()?;
        let replace = p.replace.unwrap_or(true);
        let at = p.at.map(|a| a.0);
        let component = p.device;
        let words = p.letter_words;
        let lettered = content.clone();
        in_project(s, |p, pg, page| {
            if let Some(c) = component {
                let style = plain_style(p);
                let made = rules::plan_promote(p.ledger.document(), &mut p.ids, c, content, style)?;
                let ops = with_letter_words(p.ledger.document(), made.plan.ops, &lettered, words.as_deref())?;
                p.apply_edit(pg, Makesymbol::ID, &made.plan.label, ops)?;
                let version = rules::result(p.ledger.document(), made.plan.id);
                return Ok(MakesymbolReply { version, device: Some(MadeDevice { device: c, representation: made.representation, tag: None }) });
            }
            let map = &p.pages.get(&page).ok_or(CmdError::refused("page view not found"))?.map;
            let doc = p.ledger.document();
            let mut items = Vec::new();
            for h in hs {
                match map.get(h) {
                    Some(Mapped::Item(i)) if doc.representation_of_item(i).is_none() => items.push(i),
                    Some(Mapped::Item(i)) => return Err(CmdError::refused(not_plain(doc, i))),
                    Some(_) => return Err(CmdError::refused("Make symbol takes lines, arcs and text; part of the selection already has a meaning.")),
                    None => return Err(CmdError::refused("The selection holds an object this page does not know.")),
                }
            }
            let style = plain_style(p);
            let made = rules::plan_make(&p.ledger, &mut p.ids, &mut p.indexes.tag_high, &items, content, MakeAt { page, style, at, replace })?;
            let ops = with_letter_words(p.ledger.document(), made.plan.ops, &lettered, words.as_deref())?;
            p.apply_edit(pg, Makesymbol::ID, &made.plan.label, ops)?;
            let version = rules::result(p.ledger.document(), made.plan.id);
            let device = made.placed.map(|(component, representation, tag)| MadeDevice { device: component, representation, tag: Some(tag) });
            Ok(MakesymbolReply { version, device })
        })
    }
}

// ---------------------------------------------------------------- placing

/// The key that a symbol typed as `text` has in the project: `library:key` is the built-in key where the project's standard draws that with it.
pub(crate) fn key_of(p: &crate::Project, text: &str) -> String {
    let named = p.display.libraries.named(text).and_then(Result::ok);
    let own = named.and_then(|of| symbols::taken::in_the_standard(p.ledger.document(), of.id, &of.about));
    own.map_or_else(|| text.to_string(), |s| s.key.to_string())
}

/// The symbol that `key` names and that is none of the built-in ones to the code: one the project has, with its ID, or the copy to make of one of a library.
///
/// # Errors
/// The library or the symbol it names is not there, or can't be placed from a library.
pub(crate) fn project_symbol(p: &crate::Project, key: &str) -> Result<Option<(Option<ecad_model::DefinitionId>, ecad_model::Definition)>, CmdError> {
    use symbols::drawn::Drawn;
    let doc = p.ledger.document();
    // What the standard draws under a key of the program is placed as that symbol, unless it is another thing.
    if let Some(s) = symbols::catalogue::by_key(key) {
        if !symbols::drawn::is_another(doc, s) {
            return Ok(None);
        }
        return Ok(match symbols::drawn::drawn(doc, s)? {
            Drawn::Held(id, d) => Some((Some(id), d.clone())),
            Drawn::Here(d) => Some((None, (*d).clone())),
            Drawn::Iso(_) => None,
        });
    }
    if let Some(v) = symbols::project::project_by_key(doc, key) {
        return Ok(Some((Some(v.id), v.def.clone())));
    }
    let Some(named) = p.display.libraries.named(key) else { return Ok(None) };
    let of = named.map_err(|e| CmdError::refused(e.to_string()))?;
    Ok(Some(match symbols::taken::held(doc, of.id) {
        Some(v) => (Some(v.id), v.def.clone()),
        None => (None, symbols::taken::copy(doc, of.library, &of.about, &of.definition)?),
    }))
}

/// `place {symbol: <project key>, at, rotation?, mirror?, device?, tag?}`: the
/// newest version of that project symbol. `library:key` names a symbol of a library of this computer: the project's own copy of it is
/// placed, which is made in the same step where the project has none. `None` when `key` names no such symbol.
pub(crate) fn place_project_key(
    s: &mut Session, params: &crate::devices::commands::PlaceParams, key: &str,
) -> Result<Option<ecad_electrical::devices::commands::place::PlacedProjectSymbol>, CmdError> {
    let at = params.at.0;
    if !(at.x.abs() <= ecad_electrical::commands::input::MAX_COORD && at.y.abs() <= ecad_electrical::commands::input::MAX_COORD) {
        return Err(CmdError::refused(ecad_electrical::commands::input::OUT_OF_RANGE));
    }
    let degrees = params.rotation.unwrap_or_default();
    let mirror = params.mirror.unwrap_or(false);
    // Pack re-run, bug 2: a typed tag names the new device, as for a built-in symbol.
    let tag = params.tag.clone();
    ecad_electrical::devices::commands::place::one_of(params.device.is_some(), tag.is_some(), "device")?;
    let modes = params.modes()?;
    let key = key.to_string();
    in_project(s, |p, pg, page| {
        let Some((held, def)) = project_symbol(p, &key)? else { return Ok(None) };
        let id = held.unwrap_or_else(|| p.ids.fresh());
        let doc = p.ledger.document();
        let device = params.device_id(doc)?;
        // A typed tag a device already holds is that device (a tag is an identity), as `place`
        // does for built-in symbols; devices and cables share one namespace.
        let (device, tag) = ecad_electrical::devices::commands::place::project_target(doc, device, tag.as_deref())?;
        let pl = Placement { origin: at, rotation: Radians::from(degrees), mirror, scale: ecad_electrical::symbols::drawn_scale(doc) };
        let style = plain_style(p);
        let mut plan = rules::plan_place(&p.ledger, &mut p.ids, &mut p.indexes.tag_high, page, style, id, &def, pl, device, tag)?;
        if held.is_none() {
            plan.ops.insert(0, ecad_model::Op::EmbedDefinition { id, definition: def });
        }
        let mut on_wires = ecad_electrical::wires::dropped::join(&mut p.ledger, &mut p.ids, page, &plan.ops)?;
        plan.ops.append(&mut on_wires.ops);
        let cut = ecad_electrical::wires::cut_words::cut_wires(p.ledger.document(), &on_wires);
        let on_wires_said = ecad_electrical::wires::cut_words::said(p.ledger.document(), &on_wires);
        ecad_electrical::pages::erase::merge_route_edits(&mut plan.ops);
        let across = crate::wires::in_line::join_across(p, page, params.join_in_line, &mut plan.ops)?;
        let label = if plan.additional.is_some() {
            format!("Add main symbol to {}", plan.tag)
        } else if device.is_some() {
            format!("Add symbol to {}", plan.tag)
        } else {
            "Place symbol".to_string()
        };
        // The place proposes.
        let proposed = crate::symbols::draw::plan_place(p, &plan.ops, modes, plan.component, page, at, None).map_err(CmdError::from)?;
        plan.ops.extend(proposed.ops.iter().cloned());
        let part = params.part.as_deref().map(|n| crate::libraries::parts::with_placing(p, n, &mut plan.ops, plan.component)).transpose()?;
        p.apply_edit(pg, "place", &label, plan.ops)?;
        // The symbol's own points, as a built-in symbol's place gives them (a joined device's other points are not
        // this drawing's).
        let connection_points = plan
            .connection_points
            .iter()
            .map(|(k, l, t)| ecad_electrical::devices::commands::place::PlacedPoint {
                key: Some(k.clone()),
                label: Some(l.clone()),
                connection_point: *t,
            })
            .collect();
        let joined = device.is_some();
        let proposed = crate::symbols::draw::finish_place(p, pg, plan.component, joined, &proposed);
        on_wires_said.into_iter().chain(part.into_iter().flatten()).for_each(|m| pg.echo(m));
        if let Some(shared) = &plan.additional {
            pg.echo(ecad_electrical::devices::placing::additional_words(&plan.tag, shared));
        }
        Ok(Some(ecad_electrical::devices::commands::place::PlacedProjectSymbol {
            device: plan.component,
            representation: plan.representation,
            definition: id,
            tag: plan.tag,
            joined,
            additional: plan.additional.is_some(),
            connection_points,
            cut,
            not_cut: ecad_electrical::wires::cut_words::not_cut(&on_wires),
            joined_in_line: ecad_electrical::wires::cut_words::in_line(p.ledger.document(), &across),
            proposed,
        }))
    })
}
