//! The drawn cable commands: `cableslash`, `cableadd`, `cablecore`,
//! `cablefan` and `cableview`. The interactive forms (each feature's `interact` module) commit through these.
//! `cableview` records nothing: a cable's view is presentation only ([`crate::cables::views`]).
//!
//! Each command is one definition ([`Cableslash`], [`Cableadd`], [`Cablecore`], [`Cablefan`], [`Cableview`]):
//! its params read the JSON, the rules in [`ecad_electrical::cables::commands::draw`] decide, and the command
//! commits the ops and answers with its typed reply. `cablefan` and `cableview` stay here whole: the fan's spine
//! is measured with the engine's fonts ([`crate::cables::draw`]), and a view is the session's.

use std::collections::BTreeMap;

use ecad_canvas::Session;
use ecad_electrical::CmdError;
use ecad_electrical::cables::asked::Said;
use ecad_electrical::cables::commands::draw::{self as rules, SlashTarget};
use ecad_electrical::commands::run::{Reply, Request};
use ecad_model::{CableId, Form, Item, ItemId, ItemKind, Op, Primitive, Pt, Representation, RepresentationId, RouteId, Subject, WireId};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::cables::views::{self, View};
use crate::commands::input::{Command, Typed};
use crate::commands::{in_any_page, in_project, plain_style};
use ecad_electrical::cables::cable_title;
use ecad_electrical::cables::layout::{FanEnd, MarkerEnd};
use ecad_electrical::cables::slash::MAX_CABLE_MEMBERS;
use ecad_electrical::commands::input::{Bounded, OrNull, Point, TextOrNumber, nullable};

/// The commands of this module with a typed input.
pub(crate) const TYPED: &[Typed] =
    &[Typed::of::<Cableslash>(), Typed::of::<Cableadd>(), Typed::of::<Cablecore>(), Typed::of::<Cablefan>(), Typed::of::<Cableview>()];

// ---------------------------------------------------------------- cableslash

/// The wires the slash from `from` to `to` crosses on the active page become one new cable, in crossing order,
/// with the slash as its drawing; one transaction. With `cable`, or the `tag` of a cable that exists, it
/// continues that cable, or assigns the wires to it when it is not drawn yet. Refused when it crosses no wire,
/// too many, or a wire already in a cable. `cable_type`, `length`, `cores` and `core_colours` are said of a new cable
/// only; `cableedit` changes one that exists.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CableslashParams {
    /// Where the slash starts.
    pub from: Point,
    /// Where it ends.
    pub to: Point,
    /// The new cable's tag, or the tag of a cable to continue.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tag: Option<String>,
    /// A cable to continue (or assign the wires to).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cable: Option<CableId>,
    /// The new cable's type, by ID or name (`H07RN-F 4G1.5`): one of the project's, else a new one with the cores its name
    /// says. It has at least as many cores as wires are crossed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cable_type: Option<TextOrNumber>,
    /// The new cable's length, in metres.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub length: Option<TextOrNumber>,
    /// The core each wire crossed takes (`["1", "2", "GNYE"]`), one for each wire in crossing order; without it, the type's
    /// cores in order.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cores: Option<Vec<String>>,
    /// The colours given to cores of the new cable by hand, by label, one to three each (`{"1": "BN", "3": "GN/YE"}`);
    /// without it, as each core's label or the cable type says.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub core_colours: Option<std::collections::BTreeMap<String, String>>,
}

/// A core a continuing slash crossed, and its label.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct CrossedCore {
    /// The wire, when the core has one.
    pub wire: Option<WireId>,
    /// The loose line, when the core has no wire yet.
    pub route: Option<RouteId>,
    /// The core's label.
    pub core: Option<String>,
}

/// `cableslash`'s answer: which of its three outcomes it was, told by `how`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "how", rename_all = "lowercase")]
pub enum CableslashReply {
    /// A new cable.
    New {
        /// The new cable.
        cable: CableId,
        /// The slash's line.
        item: ItemId,
        /// The slash's representation.
        representation: RepresentationId,
        /// The wires crossed, in crossing order.
        wires: Vec<WireId>,
        /// The loose lines (no wire yet) crossed, in crossing order.
        lines: Vec<RouteId>,
        /// Lines crossed that cannot join a cable.
        ignored: Vec<ItemId>,
        /// Lines touched at an end, not crossed.
        touched: Vec<WireId>,
    },
    /// The wires assigned to a cable not drawn yet.
    Assigned {
        /// The cable.
        cable: CableId,
        /// The slash's line.
        item: ItemId,
        /// The slash's representation.
        representation: RepresentationId,
        /// The wires crossed, in crossing order.
        wires: Vec<WireId>,
        /// The loose lines (no wire yet) crossed, in crossing order.
        lines: Vec<RouteId>,
        /// The core label each crossed line took, in crossing order.
        cores: Vec<Option<String>>,
        /// Lines crossed that cannot join a cable.
        ignored: Vec<ItemId>,
        /// Lines touched at an end, not crossed.
        touched: Vec<WireId>,
    },
    /// Another slash of a cable over cores it already has on this page.
    Continued {
        /// The cable.
        cable: CableId,
        /// The slash's line.
        item: ItemId,
        /// The slash's representation.
        representation: RepresentationId,
        /// The wires crossed, in crossing order.
        wires: Vec<WireId>,
        /// The cores crossed and their labels, in crossing order.
        cores: Vec<CrossedCore>,
        /// Lines crossed that cannot join a cable.
        ignored: Vec<ItemId>,
        /// Lines touched at an end, not crossed.
        touched: Vec<WireId>,
    },
}
impl Reply for CableslashReply {}

/// `cableslash`: a slash across wires.
pub enum Cableslash {}
impl Request for Cableslash {
    const ID: &'static str = "cableslash";
    type Params = CableslashParams;
    type Reply = CableslashReply;
}

impl Command for Cableslash {
    fn run(params: CableslashParams, s: &mut Session) -> Result<CableslashReply, CmdError> {
        let max = ecad_electrical::commands::input::MAX_COORD;
        let from = params.from.within(max, "from").map_err(|e| CmdError::input(e.to_string()))?;
        let to = params.to.within(max, "to").map_err(|e| CmdError::input(e.to_string()))?;
        in_project(s, |p, pg, page| {
            let doc = p.ledger.document();
            let found = rules::crossed(doc, page, from, to, p.tolerance)?;
            let target = rules::slash_target(doc, params.cable, params.tag.as_deref())?;
            let text = |v: Option<TextOrNumber>| TextOrNumber::nullable_text(v.map(Some)).flatten();
            let colour = |(core, c): (String, String)| Ok((core, ecad_electrical::wires::by_hand::colours(&c)?));
            let colours = params.core_colours.unwrap_or_default().into_iter().map(colour).collect::<Result<_, CmdError>>()?;
            let said = Said { tag: params.tag, cable_type: text(params.cable_type), length: text(params.length), cores: params.cores, colours };
            if let (SlashTarget::Assign(k) | SlashTarget::Continue(k), true) = (target, said.of_a_new_cable()) {
                let tag = cable_title(doc, k);
                return Err(CmdError::refused(format!(
                    "{tag} exists: `cable_type`, `length`, `cores` and `core_colours` are for a new cable. Change it with cableedit."
                )));
            }
            match target {
                SlashTarget::Assign(k) => run_slash_assign(p, pg, page, k, from, to, &found),
                SlashTarget::Continue(k) => crate::references::draw::cables::run_slash_continue(p, pg, page, k, from, to, &found),
                SlashTarget::New => {
                    let style = plain_style(p);
                    let plan = rules::slash_new(&p.ledger, &mut p.ids, &mut p.indexes.tag_high, page, style, from, to, &found, &said)?;
                    p.apply_edit(pg, "cableslash", "Cable", plan.ops)?;
                    let members = ecad_electrical::cables::slash::placed(p.ledger.document(), &found.members);
                    Ok(CableslashReply::New {
                        cable: plan.cable,
                        item: plan.item,
                        representation: plan.rep,
                        wires: rules::crossing_wires(&members),
                        lines: rules::crossing_lines(&members),
                        ignored: found.ignored.iter().map(|(i, _)| *i).collect(),
                        touched: found.touched.clone(),
                    })
                }
            }
        })
    }
}

// ---------------------------------------------------------------- cableadd

/// The wires join `cable`, or a new cable (tagged `tag`, or the next free tag) when `cable` is not given.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CableaddParams {
    /// The cable they join; without it, a new cable.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cable: Option<CableId>,
    /// The wires, in order.
    pub wires: Bounded<WireId, 1, MAX_CABLE_MEMBERS>,
    /// The spare core of `cable` each wire takes (`["3"]`), one for each wire in the same order; without it, the next
    /// spare ones.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cores: Option<Vec<String>>,
    /// The new cable's tag.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tag: Option<String>,
}

/// `cableadd`'s answer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct CableaddReply {
    /// The cable the wires joined.
    pub cable: CableId,
}
impl Reply for CableaddReply {}

/// `cableadd`: wires join a cable.
pub enum Cableadd {}
impl Request for Cableadd {
    const ID: &'static str = "cableadd";
    type Params = CableaddParams;
    type Reply = CableaddReply;
}

impl Command for Cableadd {
    fn run(params: CableaddParams, s: &mut Session) -> Result<CableaddReply, CmdError> {
        in_project(s, |p, pg, _| {
            let (cores, tag) = (params.cores.as_deref(), params.tag.as_deref());
            let (cable, ops) = rules::add_to_cable(&p.ledger, &mut p.ids, &mut p.indexes.tag_high, params.cable, &params.wires.0, cores, tag)?;
            p.apply_edit(pg, "cableadd", "Add to cable", ops)?;
            Ok(CableaddReply { cable })
        })
    }
}

// ---------------------------------------------------------------- cablecore

/// Sets or clears the core label of one member (`{conductor, core}`), or of every member of a cable at once
/// (`{cable, cores}`); null, empty or spaces clear. One transaction; when nothing changes, none.
#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CablecoreParams {
    /// The wire whose core label is set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wire: Option<WireId>,
    /// Its label, or null to clear it.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub core: Option<Option<String>>,
    /// The cable whose labels are all set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cable: Option<CableId>,
    /// One label (or null) per member, in member order.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cores: Option<Vec<Option<String>>>,
}

/// `cablecore`'s answer, by the form asked for: `form` says which.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "form", rename_all = "lowercase")]
pub enum CablecoreReply {
    /// Every member's label (`{cable, cores}`).
    All {
        /// The cable.
        cable: CableId,
        /// Each member's label now, in member order.
        cores: Vec<Option<String>>,
        /// Whether any label changed.
        changed: bool,
    },
    /// One member's label (`{conductor, core}`).
    One {
        /// The member's cable.
        cable: CableId,
        /// The member's wire.
        wire: WireId,
        /// Its place among the cable's members, from 0.
        index: usize,
        /// Its label now.
        core: Option<String>,
        /// Whether the label changed.
        changed: bool,
        /// Other members with the same label.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        duplicates: Vec<WireId>,
    },
}
impl Reply for CablecoreReply {}

/// `cablecore`: set or clear core labels.
pub enum Cablecore {}
impl Request for Cablecore {
    const ID: &'static str = "cablecore";
    type Params = CablecoreParams;
    type Reply = CablecoreReply;
}

impl Command for Cablecore {
    fn run(params: CablecoreParams, s: &mut Session) -> Result<CablecoreReply, CmdError> {
        if let Some(given) = params.cores {
            let cable = params.cable.ok_or(CmdError::input("`cable` (tag or hex id) is required"))?;
            return in_project(s, |p, pg, _| {
                let (cores, ops) = rules::cores(p.ledger.document(), cable, &given)?;
                let changed = !ops.is_empty();
                if changed {
                    p.apply_edit(pg, "cablecore", "Core labels", ops)?;
                }
                Ok(CablecoreReply::All { cable, cores, changed })
            });
        }
        let conductor = params.wire.ok_or(CmdError::input("`wire` (wire number or hex id) is required"))?;
        let core = params.core.ok_or(CmdError::input("`core` must be a string, or null to clear it"))?;
        in_project(s, |p, pg, _| {
            let set = rules::core(p.ledger.document(), conductor, core.as_deref())?;
            let changed = !set.ops.is_empty();
            if changed {
                p.apply_edit(pg, "cablecore", "Core label", set.ops)?;
            }
            Ok(CablecoreReply::One { cable: set.cable, wire: set.conductor, index: set.index, core: set.core, changed, duplicates: set.duplicates })
        })
    }
}

// ---------------------------------------------------------------- cablefan

/// A fanned end of a cable.
#[derive(Debug, Serialize, Deserialize, JsonSchema, Clone, Copy, PartialEq, Eq)]
pub enum FanEndParam {
    /// End A.
    A,
    /// End B.
    B,
}

impl From<FanEndParam> for MarkerEnd {
    fn from(e: FanEndParam) -> MarkerEnd {
        match e {
            FanEndParam::A => MarkerEnd::A,
            FanEndParam::B => MarkerEnd::B,
        }
    }
}

impl FanEndParam {
    /// The fanned end `e` (a fanned end is A or B: a third reference stops no end).
    fn of(e: MarkerEnd) -> FanEndParam {
        if e == MarkerEnd::A { FanEndParam::A } else { FanEndParam::B }
    }
}

/// Where the trunk joins a fanned end's spine.
#[derive(Debug, Serialize, Deserialize, JsonSchema, Clone, Copy)]
#[serde(untagged)]
pub enum FanAt {
    /// A point: the nearest point of the spine.
    Point(Point),
    /// A fraction of the spine, from 0 to 1.
    Fraction(f64),
}

/// What `cablefan`'s `at` asks for.
enum JoinAt {
    Point(Pt),
    Fraction(f64),
    Middle,
}

/// Where the trunk joins one fanned end of a cable on the active page, snapped onto the spine; null removes it
/// and the trunk joins the middle again. Works whatever the cable's view.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CablefanParams {
    /// The cable.
    pub cable: CableId,
    /// Which fanned end; needed unless `at` is a point.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end: Option<FanEndParam>,
    /// A point, a fraction of the spine from 0 to 1, or null for the middle.
    #[serde(deserialize_with = "nullable")]
    #[schemars(required, with = "OrNull<FanAt>")]
    pub at: Option<Option<FanAt>>,
}

/// `cablefan`'s answer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct CablefanReply {
    /// The cable.
    pub cable: CableId,
    /// The fanned end.
    pub end: FanEndParam,
    /// Where the trunk joins it now; null: the middle of the spine.
    pub at: Option<Point>,
    /// Whether anything changed.
    pub changed: bool,
}
impl Reply for CablefanReply {}

/// `cablefan`: where a cable's trunk joins a fanned end.
pub enum Cablefan {}
impl Request for Cablefan {
    const ID: &'static str = "cablefan";
    type Params = CablefanParams;
    type Reply = CablefanReply;
}

impl Command for Cablefan {
    fn run(params: CablefanParams, s: &mut Session) -> Result<CablefanReply, CmdError> {
        let cable = params.cable;
        let end = params.end.map(MarkerEnd::from);
        let at = match params.at.flatten() {
            None => JoinAt::Middle,
            Some(FanAt::Fraction(f)) if f.is_finite() && (0.0..=1.0).contains(&f) => JoinAt::Fraction(f),
            Some(FanAt::Fraction(_)) => return Err(CmdError::input("`at` as a fraction must be from 0 to 1")),
            Some(FanAt::Point(Point(q))) if q.x.abs() <= 1e12 && q.y.abs() <= 1e12 => JoinAt::Point(q),
            Some(FanAt::Point(_)) => return Err(CmdError::input("Point out of range.")),
        };
        in_project(s, |p, pg, page| {
            let doc = p.ledger.document();
            if !doc.cables().contains_key(&cable) {
                return Err(CmdError::NotFound(ecad_model::Noun::Cable));
            }
            let title = cable_title(doc, cable);
            let ends = ecad_electrical::cables::layout::fan_ends(
                doc,
                page,
                cable,
                p.tolerance,
                &crate::cables::draw::font_width,
                &crate::styles::draw::LOOK,
            );
            if ends.is_empty() {
                return Err(CmdError::refused(format!("Cable {title} has no fanned end on this page.")));
            }
            let name = |e: MarkerEnd| if e == MarkerEnd::A { "A" } else { "B" };
            let fe = match (end, &at) {
                (Some(e), _) => ends
                    .iter()
                    .find(|f| f.end == e)
                    .ok_or_else(|| CmdError::refused(format!("End {} of cable {title} stops at a reference; it has no spine.", name(e))))?,
                (None, JoinAt::Point(q)) => ends
                    .iter()
                    .min_by(|a, b| {
                        let d = |f: &FanEnd| f.spine.join_for(*q).map_or(f64::INFINITY, |j| j.dist(*q));
                        d(a).total_cmp(&d(b))
                    })
                    .ok_or(CmdError::refused("no fanned end"))?,
                (None, _) => return Err(CmdError::input("`end` (\"A\" or \"B\") is required unless `at` is a point")),
            };
            let sp = fe.spine;
            let join = match at {
                JoinAt::Point(q) => Some(sp.join_for(q).ok_or(CmdError::refused("Point out of range."))?),
                JoinAt::Fraction(f) => Some(sp.point(sp.tmin + f * (sp.tmax - sp.tmin))),
                JoinAt::Middle => None,
            };
            let reply = |changed| CablefanReply { cable, end: FanEndParam::of(fe.end), at: join.map(Point), changed };
            let missing = || CmdError::refused("anchor item missing");
            let ops = match (fe.anchor, join) {
                (None, None) => return Ok(reply(false)),
                (Some((_, _, old)), Some(j)) if old.near(j, 1e-9) => return Ok(reply(false)),
                (Some((rid, item, _)), None) => {
                    let before = doc.items().get(&item).cloned().ok_or_else(missing)?;
                    let rep = doc.representations().get(&rid).cloned().ok_or(CmdError::refused("anchor missing"))?;
                    vec![Op::UnlinkRepresentation { id: rid, rep }, Op::RemoveItem { id: item, item: before }]
                }
                (Some((_, item, _)), Some(j)) => {
                    let before = doc.items().get(&item).cloned().ok_or_else(missing)?;
                    let after = Item { kind: ItemKind::Primitive(Primitive::Point { at: j }), ..before.clone() };
                    vec![Op::ModifyItem { id: item, before, after }]
                }
                (None, Some(j)) => {
                    let (item, rid): (ItemId, RepresentationId) = (p.ids.fresh(), p.ids.fresh());
                    let style = plain_style(p);
                    vec![
                        Op::AddItem { id: item, item: Item::new(page, style, ItemKind::Primitive(Primitive::Point { at: j })) },
                        Op::LinkRepresentation {
                            id: rid,
                            rep: Representation {
                                texts: Default::default(),
                                description: None,
                                subject: Subject::Cable(cable),
                                page,
                                form: Form::Drawn,
                                role: ecad_model::Role::FanAnchor,
                                items: vec![item],
                                connection_points: BTreeMap::new(),
                                locked: false,
                                draws: Default::default(),
                            },
                        },
                    ]
                }
            };
            let done = reply(true);
            p.apply_edit(pg, "cablefan", "Cable join", ops)?;
            Ok(done)
        })
    }
}

// ---------------------------------------------------------------- cableview

/// A cable's view.
#[derive(Debug, Serialize, Deserialize, JsonSchema, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ViewParam {
    /// Every wire drawn, with the slash.
    Traditional,
    /// The wires fanned from one trunk.
    Fan,
    /// No slash: each core reads its cable, core and size along it. Recorded on the cable (its form).
    Text,
}

impl ViewParam {
    /// The window's view of a slash-form cable (`text` is not one: it is the cable's form).
    fn window(self) -> View {
        match self {
            ViewParam::Fan => View::Fan,
            ViewParam::Traditional | ViewParam::Text => View::Traditional,
        }
    }
}

impl From<View> for ViewParam {
    fn from(v: View) -> ViewParam {
        match v {
            View::Traditional => ViewParam::Traditional,
            View::Fan => ViewParam::Fan,
        }
    }
}

/// Shows a cable traditional, fan or as text; without `view` it toggles traditional and fan (a text cable goes
/// back to traditional), without `cable` it lists every cable's view. Traditional and fan are presentation only: nothing
/// is recorded, and they are never refused because of the project's state. Text, and leaving it, changes how the
/// cable is drawn for everyone: one recorded edit of its form.
#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CableviewParams {
    /// The cable; without it, every cable's view is listed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cable: Option<CableId>,
    /// The view to show; without it, the other one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub view: Option<ViewParam>,
}

/// `cableview`'s answer, by the form asked for: `form` says which.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "form", rename_all = "lowercase")]
pub enum CableviewReply {
    /// Every cable's view (no `cable` given).
    All {
        /// Each cable's view.
        views: BTreeMap<CableId, ViewParam>,
    },
    /// One cable's view, after showing it.
    One {
        /// The cable.
        cable: CableId,
        /// Its view now.
        view: ViewParam,
        /// Whether the view changed.
        changed: bool,
        /// Whether the view is remembered for the next time the project opens.
        remembered: bool,
        /// Why it could not be remembered, when storing it failed.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        reason: Option<String>,
        /// Said once per project when views cannot be remembered (no settings folder).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        notice: Option<String>,
    },
}
impl Reply for CableviewReply {}

/// `cableview`: show a cable traditional or fan.
pub enum Cableview {}
impl Request for Cableview {
    const ID: &'static str = "cableview";
    type Params = CableviewParams;
    type Reply = CableviewReply;
}

impl Command for Cableview {
    fn run(params: CableviewParams, s: &mut Session) -> Result<CableviewReply, CmdError> {
        let asked = params.view;
        if params.cable.is_none() && asked.is_some() {
            return Err(CmdError::input("`view` needs `cable`"));
        }
        let cable = params.cable;
        in_any_page(s, |p, pg| {
            let doc = p.ledger.document();
            let Some(k) = cable else {
                return Ok(CableviewReply::All { views: doc.cables().keys().map(|k| (*k, shown_view(doc, *k, p.view_of(*k)))).collect() });
            };
            if !doc.cables().contains_key(&k) {
                return Err(CmdError::NotFound(ecad_model::Noun::Cable));
            }
            if p.faults.fail_view_switches > 0 {
                p.faults.fail_view_switches -= 1;
                return Err(CmdError::refused("injected view switch failure"));
            }
            let current = p.view_of(k);
            let text_now = ecad_electrical::defaults::wires::cable_form(doc, k) == ecad_model::CableForm::Text;
            // Without a view: traditional and fan swap; a text cable goes back to traditional.
            let asked = asked.unwrap_or(match (text_now, current) {
                (true, _) | (false, View::Fan) => ViewParam::Traditional,
                (false, View::Traditional) => ViewParam::Fan,
            });
            let target = asked.window();
            if target == View::Fan && current != View::Fan && !ecad_electrical::cables::layout::offers_fan(doc, k) {
                return Err(CmdError::refused(format!("Cable {} {}", cable_title(doc, k), views::ONE_WIRE)));
            }
            // The form: recorded when it changes.
            let form = if asked == ViewParam::Text { ecad_model::CableForm::Text } else { ecad_model::CableForm::Slash };
            let form_ops = ecad_electrical::cables::form_ops(doc, k, form);
            let form_changed = !form_ops.is_empty();
            if form_changed {
                let label = if form == ecad_model::CableForm::Text { "Cable drawn as text" } else { "Cable drawn with a slash" };
                p.apply_edit(pg, "cableview", label, form_ops)?;
            }
            let (changed, stored) = p.set_view(pg, k, target);
            let changed = changed || form_changed;
            let (mut reason, mut notice) = (None, None);
            let remembered = match (stored, p.display.view_settings.dir()) {
                (Ok(()), Some(_)) => true,
                (Err(e), Some(_)) => {
                    reason = Some(e.to_string());
                    false
                }
                (_, None) => {
                    if changed && !p.display.said_not_remembered {
                        p.display.said_not_remembered = true;
                        notice = Some(views::NOT_REMEMBERED.to_string());
                    }
                    false
                }
            };
            Ok(CableviewReply::One { cable: k, view: shown_view(p.ledger.document(), k, target), changed, remembered, reason, notice })
        })
    }
}

/// The view cable `k` is shown in: text for a text-form cable, else the window's `view`.
fn shown_view(doc: &ecad_model::Document, k: CableId, view: View) -> ViewParam {
    match (ecad_electrical::defaults::wires::cable_form(doc, k), view) {
        (ecad_model::CableForm::Text, _) => ViewParam::Text,
        (ecad_model::CableForm::Slash, View::Traditional) => ViewParam::Traditional,
        (ecad_model::CableForm::Slash, View::Fan) => ViewParam::Fan,
    }
}

// ---------------------------------------------------------------------------------------------
// The assign rule

/// `cableslash` onto cable `k` that is not drawn: commits
/// [`ecad_electrical::cables::commands::draw::plan_slash_assign`]'s ops as one transaction, `Cable slash`.
///
/// # Errors
/// A wire already in a cable, more wires than free cores, too many members; nothing is written.
pub(crate) fn run_slash_assign(
    p: &mut crate::project::Project, pg: &mut crate::access::Pages<'_>, page: ecad_model::PageId, k: CableId, from: ecad_model::Pt,
    to: ecad_model::Pt, found: &ecad_electrical::cables::slash::Crossings,
) -> Result<CableslashReply, CmdError> {
    let style = crate::commands::plain_style(p);
    let plan = ecad_electrical::cables::commands::draw::plan_slash_assign(p.ledger.document(), &mut p.ids, page, style, k, from, to, found)?;
    p.apply_edit(pg, "cableslash", "Cable", plan.ops)?;
    let members = ecad_electrical::cables::slash::placed(p.ledger.document(), &found.members);
    Ok(CableslashReply::Assigned {
        cable: k,
        item: plan.item,
        representation: plan.rep,
        wires: rules::crossing_wires(&members),
        lines: rules::crossing_lines(&members),
        cores: plan.cores,
        ignored: found.ignored.iter().map(|(i, _)| *i).collect(),
        touched: found.touched.clone(),
    })
}
