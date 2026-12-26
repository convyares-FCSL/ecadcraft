//! `outputset` and `outputsetremove`: the project's output sets ([`ecad_model::objects::output_set`]).
//!
//! # Semantics
//! - A set is said by its id or its name, without case. No two sets have one name.
//! - A new set has every page and the project's own print settings; a copy has another's pages and settings.
//! - `left_out` is the whole list: only the pages that differ are recorded.
//!
//! This module prints nothing: `printbook`, `exportdxf` and `release` read a set.

use std::collections::{BTreeMap, BTreeSet};

use ecad_model::objects::output_set::{DxfVersion, LeftOut, OutputFormat, OutputSet, OutputSetName, OutputSettings, PrintLayer};
use ecad_model::{Document, Op, OutputSetId, PageId};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::CmdError;
use crate::commands::run::{Cx, Generic, Outcome, Pages, Reply, Request};
use crate::defaults::print::{self, PrintColour};

/// The set `said` names, by its id or its name.
///
/// # Errors
/// No such set, with the names there are.
pub fn find<'a>(doc: &'a Document, said: &str) -> Result<(OutputSetId, &'a OutputSet), CmdError> {
    let said = said.trim();
    let by_id = OutputSetId::parse(said).and_then(|id| Some((id, doc.output_sets().get(&id)?)));
    by_id.or_else(|| named(doc, said)).ok_or_else(|| {
        let names: Vec<String> = in_order(doc).iter().map(|(_, s)| s.settings.name.to_string()).collect();
        CmdError::refused(if names.is_empty() {
            "The project has no output set. Make one with `outputset`.".to_string()
        } else {
            format!("There is no output set {said:?}; there are {}.", names.join(", "))
        })
    })
}

fn named<'a>(doc: &'a Document, name: &str) -> Option<(OutputSetId, &'a OutputSet)> {
    doc.output_sets().iter().find(|(_, s)| s.settings.name.as_str().eq_ignore_ascii_case(name)).map(|(id, s)| (*id, s))
}

/// The output sets by name.
pub fn in_order(doc: &Document) -> Vec<(OutputSetId, &OutputSet)> {
    let mut out: Vec<_> = doc.output_sets().iter().map(|(id, s)| (*id, s)).collect();
    out.sort_by_cached_key(|(id, s)| (s.settings.name.to_string().to_lowercase(), *id));
    out
}

/// The output sets a release writes, by name.
pub fn released(doc: &Document) -> Vec<(OutputSetId, &OutputSettings)> {
    in_order(doc).into_iter().filter(|(_, s)| s.settings.release).map(|(id, s)| (id, &s.settings)).collect()
}

/// The start of `set`'s file names, after `base`.
pub fn file_stem(base: &str, set: &OutputSettings) -> String {
    format!("{base} {}", crate::releases::release::clean_stem(set.name.as_str()))
}

/// Whether a print without the layers `without` leaves out what is on layer `layer`.
pub fn leaves_out(without: &BTreeSet<PrintLayer>, layer: &str) -> bool {
    without.iter().any(|l| {
        let own = match l {
            PrintLayer::WireLabels => crate::wires::LABEL_LAYER,
            PrintLayer::LocationBoxes => crate::locations::LAYER,
            PrintLayer::LinkLines => crate::devices::commands::symbol_links::LAYER,
            PrintLayer::PanelLabels => crate::panel::LABEL_LAYER,
        };
        own == layer
    })
}

/// `name`, or with the first number that makes it no other set's.
fn free_name(doc: &Document, name: &str) -> Result<OutputSetName, CmdError> {
    let numbered = (2u32..).map(|n| format!("{name} {n}"));
    let free = std::iter::once(name.to_string()).chain(numbered).find(|n| named(doc, n).is_none()).unwrap_or_default();
    OutputSetName::new(&free).map_err(|e| CmdError::input(e.to_string()))
}

/// What a page leaves out, said to `outputset`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LeftOutParam {
    /// The page.
    pub page: PageId,
    /// The sheets of a report, counted from 0 (default: the whole page, however many sheets it has).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sheets: Option<BTreeSet<u32>>,
}

/// Makes an output set, or changes one: which pages it leaves out and how it is written. `printbook`, `exportdxf` and
/// `release` write it. Only what is given changes. One transaction.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct OutputsetParams {
    /// The set to change, by its id or name (default: a new set).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub set: Option<String>,
    /// For a new set: the set whose pages and settings it starts with (default: every page, printed as the project says).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub copy: Option<String>,
    /// Its name, at most 40 characters.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// The pages it leaves out, the whole list. A page not listed is in it, a page added later too.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub left_out: Option<Vec<LeftOutParam>>,
    /// `pdf`, or `dxf` (one file per sheet).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub format: Option<OutputFormat>,
    /// The DXF version.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dxf_version: Option<DxfVersion>,
    /// Symbols as plain shapes in the DXF files, not blocks.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub explode: Option<bool>,
    /// `mono` (all in black) or `colour`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub colour: Option<crate::commands::input::Said<PrintColour>>,
    /// Lines in their weights.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lineweights: Option<bool>,
    /// Sheet text in the regular face, not semi-bold as on screen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub regular_text: Option<bool>,
    /// Pages not released carry the project's watermark text (`print.draft_text`, set in Publish); off unless the project's
    /// own pages carry it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub watermark: Option<bool>,
    /// Every page says in its foot which day it was printed; off unless the project's own pages do.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub print_date: Option<bool>,
    /// What its pages are drawn without, the whole list.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub without: Option<BTreeSet<PrintLayer>>,
    /// A release writes it beside the book.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub release: Option<bool>,
}

/// What `outputset` answers.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct OutputsetReply {
    /// The set.
    pub set: OutputSetId,
    /// Its name now.
    pub name: String,
    /// Whether anything changed.
    pub changed: bool,
    /// What was done, in words.
    pub message: String,
}

impl Reply for OutputsetReply {}

/// `outputset`: makes or changes an output set.
pub enum Outputset {}
impl Request for Outputset {
    const ID: &'static str = "outputset";
    type Params = OutputsetParams;
    type Reply = OutputsetReply;
}

/// A new set as the project prints: every page, in black or colour and with the watermark and the print date as it says.
fn as_printed(doc: &Document) -> Result<OutputSet, CmdError> {
    let marks = print::Marks::of_project(doc);
    let settings = OutputSettings {
        name: free_name(doc, "New set")?,
        format: OutputFormat::default(),
        dxf_version: DxfVersion::default(),
        explode: false,
        black: print::mono_of(doc, None),
        line_weights: true,
        regular_text: false,
        watermark: marks.watermark,
        print_date: marks.print_date,
        without: BTreeSet::new(),
        release: false,
    };
    Ok(OutputSet { settings, left_out: BTreeMap::new() })
}

impl OutputsetParams {
    /// The settings `s` with what is given here.
    fn settings(&self, doc: &Document, own: Option<OutputSetId>, s: OutputSettings) -> Result<OutputSettings, CmdError> {
        let name = match self.name.as_deref().map(str::trim) {
            None => s.name,
            Some(n) => {
                let name = OutputSetName::new(n).map_err(|e| CmdError::input(format!("An output set's name: {e}")))?;
                if named(doc, n).is_some_and(|(id, _)| Some(id) != own) {
                    return Err(CmdError::refused(format!("Another output set is called {name}.")));
                }
                name
            }
        };
        Ok(OutputSettings {
            name,
            format: self.format.unwrap_or(s.format),
            dxf_version: self.dxf_version.unwrap_or(s.dxf_version),
            explode: self.explode.unwrap_or(s.explode),
            black: self.colour.map_or(s.black, |c| c.0 == PrintColour::Mono),
            line_weights: self.lineweights.unwrap_or(s.line_weights),
            regular_text: self.regular_text.unwrap_or(s.regular_text),
            watermark: self.watermark.unwrap_or(s.watermark),
            print_date: self.print_date.unwrap_or(s.print_date),
            without: self.without.clone().unwrap_or(s.without),
            release: self.release.unwrap_or(s.release),
        })
    }

    fn left_out(&self) -> Option<BTreeMap<PageId, LeftOut>> {
        let of = |l: &LeftOutParam| (l.page, l.sheets.clone().map_or(LeftOut::Page, LeftOut::Sheets));
        Some(self.left_out.as_ref()?.iter().filter(|l| l.sheets.as_ref().is_none_or(|s| !s.is_empty())).map(of).collect())
    }
}

impl Generic for Outputset {
    const TITLE: &'static str = "Output Set";
    const PAGES: Pages = Pages::Any;

    fn run(p: OutputsetParams, cx: &mut Cx<'_>) -> Result<Outcome<OutputsetReply>, CmdError> {
        let doc = cx.doc;
        let Some(said) = &p.set else {
            let mut set = match &p.copy {
                None => as_printed(doc)?,
                Some(from) => {
                    let mut set = find(doc, from)?.1.clone();
                    let room = ecad_model::naming::text::clip(set.settings.name.as_str(), 30);
                    set.settings.name = free_name(doc, &format!("{room} copy"))?;
                    set
                }
            };
            set.settings = p.settings(doc, None, set.settings)?;
            set.left_out = p.left_out().unwrap_or(set.left_out);
            let id: OutputSetId = cx.ids.fresh();
            let name = set.settings.name.to_string();
            let reply = OutputsetReply { set: id, message: format!("Made output set {name}."), name, changed: true };
            return Ok(Outcome::edit("New output set", vec![Op::CreateOutputSet { id, set }], reply).echo_message());
        };
        if p.copy.is_some() {
            return Err(CmdError::refused("`copy` is for a new set: leave `set` out."));
        }
        let (id, was) = find(doc, said)?;
        let after = p.settings(doc, Some(id), was.settings.clone())?;
        let name = after.name.to_string();
        let mut ops = Vec::new();
        if after != was.settings {
            ops.push(Op::ModifyOutputSet { id, before: was.settings.clone(), after });
        }
        if let Some(now) = p.left_out() {
            for page in was.left_out.keys().chain(now.keys()).copied().collect::<BTreeSet<_>>() {
                let (before, after) = (was.left_out.get(&page).cloned(), now.get(&page).cloned());
                if before != after {
                    ops.push(Op::SetOutputPage { id, page, before, after });
                }
            }
        }
        let changed = !ops.is_empty();
        let message = if changed { format!("Changed output set {name}.") } else { format!("Output set {name} is so already.") };
        Ok(Outcome::edit_if_any("Output set", ops, OutputsetReply { set: id, name, changed, message }).echo_message())
    }
}

/// Removes an output set. Its files stay. One transaction.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct OutputsetremoveParams {
    /// The set, by its id or name.
    pub set: String,
}

/// `outputsetremove`: removes an output set.
pub enum Outputsetremove {}
impl Request for Outputsetremove {
    const ID: &'static str = "outputsetremove";
    type Params = OutputsetremoveParams;
    type Reply = OutputsetReply;
}

impl Generic for Outputsetremove {
    const TITLE: &'static str = "Remove Output Set";
    const PAGES: Pages = Pages::Any;

    fn run(p: OutputsetremoveParams, cx: &mut Cx<'_>) -> Result<Outcome<OutputsetReply>, CmdError> {
        let (id, set) = find(cx.doc, &p.set)?;
        let name = set.settings.name.to_string();
        let reply = OutputsetReply { set: id, message: format!("Removed output set {name}."), name, changed: true };
        Ok(Outcome::edit("Remove output set", vec![Op::DeleteOutputSet { id, set: set.clone() }], reply).echo_message())
    }
}
