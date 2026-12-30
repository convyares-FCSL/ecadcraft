//! The session commands `showtext`, `hiddentext` and `showwireorder`. Writes commit
//! through [`crate::project::Project::apply_edit`] as one transaction; `textstyle`, `pagetexts`,
//! `textplace` and `defaults` are generic commands in `ecad_electrical::styles::commands`, run by
//! [`crate::generic`].
//!
//! Each command is a thin shim: the rules in [`ecad_drawing_style::text::commands`] decide, and the
//! shim commits the ops and answers with its reply.

use ecad_canvas::{CommandSpec, Session};
use ecad_drawing_style::text::commands::{self as rules, ShowLevel, ShowTarget};
use ecad_electrical::CmdError;
use ecad_electrical::commands::request::{Reply, Request};
use ecad_model::Word;
use ecad_model::{DeviceId, PageId, RepresentationId, WireId};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::commands::input::{Command, Typed};
use crate::commands::{in_any_page, in_project};
use ecad_electrical::commands::input::{Said, nullable};
use ecad_model::look::{ShowAs, ShownText};

/// The commands of this module with a typed input.
pub(crate) const TYPED: &[Typed] = &[Typed::of::<Showtext>(), Typed::of::<Hiddentext>(), Typed::of::<Showwireorder>()];

/// The commands of this module, appended to the registry by [`crate::commands::specs`].
pub(crate) fn specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec::new(Showtext::ID, "Show/Hide Text", crate::commands::input::typed::<Showtext>)
            .interactive(crate::styles::interact::showtext)
            .noundo(),
        CommandSpec::new(Hiddentext::ID, "Show Hidden Text", crate::commands::input::typed::<Hiddentext>).noundo(),
        CommandSpec::new(Showwireorder::ID, "Show Wire Order", crate::commands::input::typed::<Showwireorder>).noundo(),
    ]
}

// ---------------------------------------------------------------- showtext

/// Whether a text is shown, at one level: a symbol, a device, a wire, a cable or a page (at most one of them; none
/// is the project). Null inherits. Whether the tag is printed alone or with its function and location is the default
/// `text.tag.form`, set at a symbol, a page or the project with `setdefault`.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ShowtextParams {
    /// The text.
    pub kind: ShownText,
    /// Shown (yes), hidden (no), once per run (first, tag only) or where the page or the box says another (differs, location
    /// and function only), or null to inherit.
    #[serde(deserialize_with = "nullable")]
    #[schemars(required, with = "ecad_electrical::commands::input::OrNull<Said<ShowAs>>")]
    pub show: Option<Option<Said<ShowAs>>>,
    /// A symbol of a device.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub representation: Option<RepresentationId>,
    /// A device.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device: Option<DeviceId>,
    /// A wire.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wire: Option<WireId>,
    /// A cable (the length drawn beside a text cable).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cable: Option<ecad_model::CableId>,
    /// A page.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page: Option<PageId>,
}

impl ShowtextParams {
    /// A `showtext` call for text `kind` with `show` (null inherits), at the project level until a target is set.
    pub fn new(kind: ShownText, show: Option<ShowAs>) -> ShowtextParams {
        ShowtextParams { kind, show: Some(show.map(Said)), representation: None, device: None, wire: None, cable: None, page: None }
    }
}

/// The level a `showtext` call set, as its reply names it.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ShowLevelWord {
    /// One symbol.
    Symbol,
    /// A device.
    Device,
    /// A wire.
    Wire,
    /// A cable.
    Cable,
    /// A page.
    Page,
    /// The project.
    Project,
}

/// What `showtext` answers: the level and its object, the kind, and the visibility now set.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct ShowtextReply {
    /// The level set.
    pub level: ShowLevelWord,
    /// The level's object: the symbol, device, wire or page (null: the project).
    pub target: Option<String>,
    /// The text.
    pub kind: ShownText,
    /// The visibility set (null: inherits).
    pub show: Option<String>,
    /// Whether anything changed.
    pub changed: bool,
}

impl Reply for ShowtextReply {}

/// `showtext`: whether a kind of text shows, at one level.
pub enum Showtext {}
impl Request for Showtext {
    const ID: &'static str = "showtext";
    type Params = ShowtextParams;
    type Reply = ShowtextReply;
}

impl Command for Showtext {
    fn run(params: ShowtextParams, s: &mut Session) -> Result<ShowtextReply, CmdError> {
        let kind = params.kind;
        let show = params.show.flatten().map(|s| s.0);
        let target = ShowTarget {
            representation: params.representation,
            component: params.device,
            conductor: params.wire,
            cable: params.cable,
            page: params.page,
        };
        in_project(s, |p, pg, _| {
            let doc = p.ledger.document();
            let level = rules::show_level(doc, &target)?;
            let ops = rules::show_ops(doc, level, kind, show)?;
            let label = rules::show_label(doc, level, kind, show);
            let changed = !ops.is_empty();
            if changed {
                p.apply_edit(pg, Showtext::ID, &label, ops)?;
            }
            let (level, target) = match level {
                ShowLevel::Symbol(r, _) => (ShowLevelWord::Symbol, Some(r.hex())),
                ShowLevel::Device(c) => (ShowLevelWord::Device, Some(c.hex())),
                ShowLevel::Wire(c) => (ShowLevelWord::Wire, Some(c.hex())),
                ShowLevel::Cable(c) => (ShowLevelWord::Cable, Some(c.hex())),
                ShowLevel::Page(pg) => (ShowLevelWord::Page, Some(pg.hex())),
                ShowLevel::Project => (ShowLevelWord::Project, None),
            };
            Ok(ShowtextReply { level, target, kind, show: show.map(|s| s.word().to_string()), changed })
        })
    }
}

/// Show Hidden Text on, off, or toggled when `on` is absent. Display only.
#[derive(Serialize, Deserialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
pub struct HiddentextParams {
    /// On or off (default: toggle).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on: Option<bool>,
}

/// What `hiddentext` answers: whether hidden text shows now.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct HiddentextReply {
    /// Whether hidden text shows.
    pub on: bool,
    /// Whether that changed.
    pub changed: bool,
}

impl Reply for HiddentextReply {}

/// `hiddentext`: Show Hidden Text on or off.
pub enum Hiddentext {}
impl Request for Hiddentext {
    const ID: &'static str = "hiddentext";
    type Params = HiddentextParams;
    type Reply = HiddentextReply;
}

impl Command for Hiddentext {
    fn run(params: HiddentextParams, s: &mut Session) -> Result<HiddentextReply, CmdError> {
        let on = params.on;
        in_any_page(s, |p, pg| {
            let want = on.unwrap_or(!p.display.extras.hidden_text);
            let changed = p.set_hidden_text(pg, want);
            Ok(HiddentextReply { on: want, changed })
        })
    }
}

/// Wire order on the pages on, off, or toggled when `on` is absent: at each device, its place in the order its net is
/// wired in. Display only; a print and a DXF made while it is on have the numbers too.
#[derive(Serialize, Deserialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
pub struct ShowwireorderParams {
    /// On or off (default: toggle).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on: Option<bool>,
}

/// What `showwireorder` answers: whether the numbers show now.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct ShowwireorderReply {
    /// Whether the numbers show.
    pub on: bool,
    /// Whether that changed.
    pub changed: bool,
}

impl Reply for ShowwireorderReply {}

/// `showwireorder`: the wire order numbers on or off.
pub enum Showwireorder {}
impl Request for Showwireorder {
    const ID: &'static str = "showwireorder";
    type Params = ShowwireorderParams;
    type Reply = ShowwireorderReply;
}

impl Command for Showwireorder {
    fn run(params: ShowwireorderParams, s: &mut Session) -> Result<ShowwireorderReply, CmdError> {
        in_any_page(s, |p, pg| {
            let want = params.on.unwrap_or(!p.display.extras.wire_order);
            Ok(ShowwireorderReply { on: want, changed: p.set_wire_order(pg, want) })
        })
    }
}
