//! `titleblockimport`: a new frame from a DXF, or a logo into a title
//! block's item. It reads the DXF with CADCraft's reader ([`crate::title_blocks::dxf`]), so it is the
//! engine's; the other title block commands are generic ([`ecad_drawing_style::title_blocks::commands`]).

use cadcraft_engine::{CommandSpec, Session};
use ecad_electrical::CmdError;
use ecad_electrical::commands::request::{Reply, Request};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::commands::input::{Command, Typed};

/// The command of this module with a typed input.
pub(crate) const TYPED: &[Typed] = &[Typed::of::<Titleblockimport>()];

/// The command of this module.
pub(crate) fn specs() -> Vec<CommandSpec> {
    vec![CommandSpec::new(Titleblockimport::ID, "Import Title Block", crate::commands::input::typed::<Titleblockimport>).noundo()]
}

/// A new frame from a DXF drawing (`{path | dxf, sheet?, name?}`), or a DXF drawing put into a logo item (`{id |
/// name, item, path | dxf}`). One transaction.
#[derive(Deserialize, Serialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
pub struct TitleblockimportParams {
    /// The DXF file to read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    /// The DXF file's text (instead of `path`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dxf: Option<String>,
    /// A new frame: the sheet it is drawn for (default the project's).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sheet: Option<String>,
    /// A new frame: its name; a logo: the frame (or `id`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// A logo: the frame (an id or a name).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// A logo: the logo item's number (from 0).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub item: Option<u64>,
}

/// What `titleblockimport` answers: the logo it filled, or the frame it made.
///
/// The two shapes keep the keys agents have always read: untagged, `Logo` tried first.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
#[serde(untagged)]
pub enum TitleblockimportReply {
    /// A drawing put into a logo item.
    Logo {
        /// Always true: the logo was written.
        changed: bool,
        /// The frame.
        id: String,
        /// The logo item's number.
        item: u64,
        /// How many shapes the logo holds now.
        shapes: usize,
    },
    /// A new frame from a drawing.
    Frame {
        /// Always true: the frame was made.
        changed: bool,
        /// The new frame.
        id: String,
        /// Its name.
        name: String,
        /// How many items its block has.
        items: usize,
        /// How many of the drawing's entities were left out.
        skipped: usize,
    },
}

impl Reply for TitleblockimportReply {}

/// `titleblockimport`: a new frame from a DXF drawing, or a drawing into a logo item.
pub enum Titleblockimport {}
impl Request for Titleblockimport {
    const ID: &'static str = "titleblockimport";
    type Params = TitleblockimportParams;
    type Reply = TitleblockimportReply;
}

impl Command for Titleblockimport {
    fn run(params: TitleblockimportParams, s: &mut Session) -> Result<TitleblockimportReply, CmdError> {
        crate::title_blocks::dxf::run_import(s, &params)
    }
}
