//! `project`: the project at a glance, the read an agent starts from: its title, its pages in
//! book order and its folders, how many devices, wires, cables and nets it has, and its head.
//!
//! Excludes: what is not in the document (its file, whether it is saved, who may write it: the
//! `ecad_project` tool of `ecad-mcp`), and the lists themselves (`devices`, `nets`, `cablelist`).

use ecad_model::document::page::{GenKind, PageKind};
use ecad_model::{DeviceId, Document, FolderId, PageId};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::commands::run::{Access, Cx, Generic, Outcome, Pages, Reply, Request};
use crate::error::CmdError;

/// The project at a glance: its title and drawing number, its pages in book order, its folders,
/// how many devices, wires, cables and nets (with a wire) it has, and its head transaction.
/// Read only. The lists are `devices`, `nets` and `cablelist`.
#[derive(Serialize, Deserialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
#[schemars(extend("properties" = {}))]
pub struct ProjectParams {}

/// The project at a glance.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct ProjectOverview {
    /// The project title.
    pub title: Option<String>,
    /// The drawing number.
    pub drawing_number: Option<String>,
    /// The sequence number of the last transaction (0: none yet).
    pub head: u64,
    /// The pages, in book order.
    pub pages: Vec<ProjectPage>,
    /// The folders.
    pub folders: Vec<ProjectFolder>,
    /// How many devices.
    pub devices: usize,
    /// How many wires.
    pub wires: usize,
    /// How many cables.
    pub cables: usize,
    /// How many nets with at least one wire.
    pub nets: usize,
}
impl Reply for ProjectOverview {}

/// A page as `project` lists it.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct ProjectPage {
    /// The page.
    pub page: PageId,
    /// Its number as shown (`3`, `105a`).
    pub number: String,
    /// Its title.
    pub title: String,
    /// What it is: a page a person draws on (`drawn`), a panel layout page (`panel`), or what ECAD draws on it from the project
    /// (nothing can be drawn on those). The other words are `newpage`'s `generated` words.
    pub kind: ProjectPageKind,
    /// The one terminal strip a terminal plan shows (none: a plan of every strip, or another page).
    pub strip: Option<DeviceId>,
    /// The report it shows, on a page of one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub report: Option<ecad_model::ReportId>,
    /// The folder it is in (none: the top level).
    pub folder: Option<FolderId>,
}

/// What a page is, as `project` lists it.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ProjectPageKind {
    /// A page a person draws on.
    Drawn,
    /// The cover.
    Cover,
    /// The table of contents.
    Contents,
    /// The revision list.
    Revisions,
    /// The bill of materials by location.
    #[serde(rename = "bom-location")]
    BomLocation,
    /// A terminal plan.
    TerminalBlocks,
    /// The cable schedule.
    Cables,
    /// The PLC nodes.
    #[serde(rename = "plcnodes")]
    PlcNodes,
    /// The I/O list.
    #[serde(rename = "iolist")]
    IoList,
    /// The I/O test sheet.
    #[serde(rename = "iotest")]
    IoTest,
    /// The network page.
    Network,
    /// The cable types used.
    #[serde(rename = "cable-types")]
    CableTypes,
    /// The fuse list.
    Fuses,
    /// A report: `report` names it.
    Report,
    /// The wire types used.
    #[serde(rename = "wire-types")]
    WireTypes,
    /// An enclosure's panel layout page (`newpage {location}` makes it).
    #[serde(rename = "panel")]
    PanelLayout,
}

impl ProjectPageKind {
    /// The kind of a page of kind `kind`.
    pub fn of(kind: PageKind) -> ProjectPageKind {
        match kind {
            PageKind::Drawn => ProjectPageKind::Drawn,
            PageKind::TerminalStrip { .. } => ProjectPageKind::TerminalBlocks,
            PageKind::Report { .. } => ProjectPageKind::Report,
            PageKind::PanelLayout { .. } => ProjectPageKind::PanelLayout,
            PageKind::Generated(what) => match what {
                GenKind::Cover => ProjectPageKind::Cover,
                GenKind::Contents => ProjectPageKind::Contents,
                GenKind::Revisions => ProjectPageKind::Revisions,
                GenKind::BomLocation => ProjectPageKind::BomLocation,
                GenKind::TerminalBlocks => ProjectPageKind::TerminalBlocks,
                GenKind::Cables => ProjectPageKind::Cables,
                GenKind::PlcNodes => ProjectPageKind::PlcNodes,
                GenKind::IoList => ProjectPageKind::IoList,
                GenKind::IoTest => ProjectPageKind::IoTest,
                GenKind::Network => ProjectPageKind::Network,
                GenKind::CableTypes => ProjectPageKind::CableTypes,
                GenKind::Fuses => ProjectPageKind::Fuses,
                GenKind::Report => ProjectPageKind::Report,
                GenKind::WireTypes => ProjectPageKind::WireTypes,
            },
        }
    }
}

/// A folder as `project` lists it.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct ProjectFolder {
    /// The folder.
    pub folder: FolderId,
    /// Its name.
    pub name: String,
    /// The folder it is in (none: the top level).
    pub parent: Option<FolderId>,
}

/// `project`: the project at a glance.
pub enum Project {}
impl Request for Project {
    const ID: &'static str = "project";
    type Params = ProjectParams;
    type Reply = ProjectOverview;
}

impl Generic for Project {
    const TITLE: &'static str = "Project";
    const PAGES: Pages = Pages::Any;
    const ACCESS: Access = Access::Reads;

    fn run(_: ProjectParams, cx: &mut Cx<'_>) -> Result<Outcome<ProjectOverview>, CmdError> {
        Ok(Outcome::answer(overview(cx.doc, cx.ledger.head())))
    }
}

/// The project in `doc`, at transaction `head`.
pub fn overview(doc: &Document, head: u64) -> ProjectOverview {
    let pages = doc
        .page_order()
        .iter()
        .filter_map(|id| {
            let pg = doc.pages().get(id)?;
            Some(ProjectPage {
                page: *id,
                number: ecad_model::document::book::page_number(doc, *id),
                title: pg.title.to_string(),
                kind: ProjectPageKind::of(pg.kind),
                strip: pg.kind.strip(),
                report: pg.kind.report(),
                folder: pg.folder,
            })
        })
        .collect();
    let folders = doc.folders().iter().map(|(id, f)| ProjectFolder { folder: *id, name: f.name.to_string(), parent: f.parent }).collect();
    let conn = doc.connectivity();
    ProjectOverview {
        title: crate::pages::frames::project_text(doc, "title"),
        drawing_number: crate::pages::frames::project_text(doc, "drawing_number"),
        head,
        pages,
        folders,
        devices: doc.devices().len(),
        wires: doc.wires().len(),
        cables: doc.cables().len(),
        nets: conn.nets().filter(|(_, n)| !n.wires.is_empty()).count(),
    }
}
