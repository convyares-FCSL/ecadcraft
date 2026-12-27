//! The page commands that need the session: `newpage` (a panel layout page by `location` too), `openpage`,
//! `deleteenclosure` (its page may be the one shown) and `ecadinspect` (a read-only snapshot). `renamepage` and `movepage` are generic
//! ([`ecad_electrical::pages::commands::page_edits`]).
//!
//! Each command is a thin shim: its params read the JSON, the rules in
//! [`ecad_electrical::pages::commands::sheets`] decide, and the shim commits the ops and answers with its typed
//! reply. Opening a page is the session's. `ecadinspect` answers with the debugger's snapshot
//! ([`InspectSnapshot`]), a JSON document in the inspector's own format.

use ecad_canvas::Session;
use ecad_electrical::CmdError;
use ecad_electrical::commands::input::Bounded;
use ecad_electrical::commands::run::{Reply, Request};
use ecad_electrical::language::Prints;
use ecad_electrical::pages::commands::sheets as rules;
use ecad_electrical::panel::commands as panel_rules;
use ecad_model::{DeviceId, FolderId, PageId};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::commands::input::{Command, Typed};
use crate::commands::{in_any_page, in_project};

/// The commands of this module with a typed input.
pub(crate) const TYPED: &[Typed] = &[Typed::of::<Newpage>(), Typed::of::<Openpage>(), Typed::of::<Ecadinspect>(), Typed::of::<Deleteenclosure>()];

/// Open `page` (or bring it to the front): its document.
fn open(s: &mut Session, page: PageId) -> Result<u64, CmdError> {
    in_any_page(s, |p, pg| p.open_page(pg, page).map_err(CmdError::from))
}

/// A new page, opened: right after page `after` in its folder, else last in `folder`; numbered `number`, else the
/// next after the page before it (or a folder's start number for its first page). A type such as "front" or
/// "report" needs `generated`.
#[derive(Serialize, Deserialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
pub struct NewpageParams {
    /// The title (default: the kind's or type's name, else "new").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// The page number, such as "105"; null for the next number.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub number: Option<String>,
    /// The folder it goes last in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub folder: Option<FolderId>,
    /// The page it goes right after, in that page's folder.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<PageId>,
    /// The page type's ID or name, such as "schematic".
    #[serde(default, rename = "type", skip_serializing_if = "Option::is_none")]
    pub ty: Option<String>,
    /// The report the page shows, by its id or name, such as "Wire list": a page of that report.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub report: Option<String>,
    /// A page of a new report, made in the same transaction (one undo removes both): its choices, as `report` takes them; not
    /// with `report`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub new_report: Option<ecad_electrical::reports::commands::report::ReportParams>,
    /// A generated page's kind.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub generated: Option<ecad_model::GenKind>,
    /// The one terminal strip a terminal plan shows.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub strip: Option<DeviceId>,
    /// A terminal plan's style.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub style: Option<ecad_electrical::defaults::strip_pages::StripPageForm>,
    /// A panel layout page: the location (`+CP1`) whose enclosure it shows. Its page opens when it has one; a
    /// location with no enclosure gets one of the standard's sizes in the same transaction.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub location: Option<String>,
    /// With `location`: the detail page of this rail of its enclosure (the face cropped round the rail and its
    /// devices, at 1:2), opened when it has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rail: Option<ecad_model::PanelItemId>,
    /// With `location`: one page of these rails of one face (two rails per page, say): the face's whole width, from
    /// halfway to what the next rail above holds (or the face's top) to halfway to what the next rail below holds (or its bottom), with
    /// everything mounted there, at 1:2; opened when it has one. Not with `rail` or `area`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rails: Option<Bounded<ecad_model::PanelItemId, 1, MAX_RAILS>>,
    /// With `location`: one page of this rectangle of the mounting plate (millimetres from its bottom-left corner)
    /// with everything mounted in it, at 1:2; opened when it has one. Not with `rail` or `rails`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub area: Option<PlateArea>,
    /// With `location`: a further page of these whole faces of its enclosure (`["left-outside","right-outside"]`), at the first scale at
    /// which they fit. Always a new page; it is the enclosure's overview only when that has none. Not with `rail`, `rails` or `area`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub views: Option<ecad_model::objects::panel::ViewSet>,
    /// With `location`: the drilling drawing of this fitted plate of its enclosure by itself, at the first scale from 1:1 down at which it
    /// fits; opened when it has one. Not with the others.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plate: Option<ecad_model::PanelItemId>,
    /// A new top-level folder for the page, made in the same transaction (one undo removes both); not with
    /// `folder` or `after`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub new_folder: Option<NewFolder>,
}

/// Most rails `newpage {rails}` names.
pub const MAX_RAILS: usize = 99;

/// A rectangle of a mounting plate: its low (bottom-left) and high (top-right) corners.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, Copy)]
#[serde(deny_unknown_fields)]
pub struct PlateArea {
    pub lo: ecad_model::objects::panel::FacePt,
    pub hi: ecad_model::objects::panel::FacePt,
}

/// The new folder `newpage {new_folder}` makes for its page, in the same transaction.
#[derive(Serialize, Deserialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
pub struct NewFolder {
    /// The folder's name: 1 to 100 characters.
    pub name: String,
    /// Its start number: 1 to 6 digits ("100"); absent or blank for none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start: Option<String>,
}

/// The page `newpage` made and opened.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct NewpageReply {
    /// The new page.
    pub page: PageId,
    /// The drawing document that shows it.
    pub document: u64,
    /// Its number.
    pub number: String,
}
impl Reply for NewpageReply {}

/// `newpage`: a new page, opened.
pub enum Newpage {}
impl Request for Newpage {
    const ID: &'static str = "newpage";
    type Params = NewpageParams;
    type Reply = NewpageReply;
}

impl Command for Newpage {
    fn run(params: NewpageParams, s: &mut Session) -> Result<NewpageReply, CmdError> {
        let part = params.rail.is_some() || params.rails.is_some() || params.area.is_some() || params.views.is_some() || params.plate.is_some();
        if part && params.location.is_none() {
            return Err(CmdError::input("`rail`, `rails`, `area`, `views` and `plate` are for a panel layout page; give its `location` too"));
        }
        if let Some(location) = params.location.clone() {
            return panel_page(params, &location, s);
        }
        let report = match (&params.report, &params.new_report) {
            (Some(_), Some(_)) => return Err(CmdError::input("`new_report` makes the page's report; leave out `report`")),
            (None, None) => None,
            (None, Some(new)) => Some(in_project(s, |p, _, _| {
                let (id, r, name) = ecad_electrical::reports::commands::report::plan_new(p.ledger.document(), &mut p.ids, new)?;
                Ok((id, name, Some(ecad_model::Op::CreateReport { id, report: r })))
            })?),
            (Some(said), None) => Some(in_project(s, |p, _, _| {
                let (id, r) = ecad_electrical::reports::commands::report::find(p.ledger.document(), said)?;
                Ok((id, r.name.to_string(), None))
            })?),
        };
        let kind = rules::new_page_kind(params.generated, params.style, params.strip, report.as_ref().map(|(id, ..)| *id))?;
        let default_title = match (kind.generated, kind.style) {
            (Some(ecad_model::GenKind::TerminalBlocks), Some(ecad_electrical::defaults::strip_pages::StripPageForm::Graphic)) => {
                ecad_electrical::terminal_strips::pages::TITLE
            }
            (g, _) => g.map_or("new", |g| g.title()),
        };
        let (page, number) = in_project(s, |p, pg, _| {
            let (page_type, type_title) = rules::new_page_type(p.ledger.document(), &kind, params.after, params.ty.as_deref())?;
            // A plan of one strip is titled by it, so two read apart in the Book.
            let style = match kind.style {
                Some(ecad_electrical::defaults::strip_pages::StripPageForm::Graphic) => ecad_electrical::terminal_strips::pages::Style::Graphic,
                _ => ecad_electrical::terminal_strips::pages::Style::Table,
            };
            let of_strip = kind.strip.and_then(|c| ecad_electrical::terminal_strips::pages::title_of_strip(p.ledger.document(), c, style));
            let (report_name, made) = report.map(|(_, name, made)| (name, made)).unzip();
            let title = params.title.or(type_title).or(of_strip).or(report_name.map(|name| {
                let doc = p.ledger.document();
                let name = ecad_electrical::language::Language::of(doc).say(&name).to_string();
                // Pages of reports of their own are told apart by a number.
                let taken = |t: &String| made.is_some() && doc.pages().values().any(|x| x.title.as_str() == t);
                let numbered = (2u32..).map(|n| format!("{name} {n}"));
                std::iter::once(name.clone()).chain(numbered).find(|t| !taken(t)).unwrap_or_default()
            }));
            let title = title.unwrap_or_else(|| ecad_electrical::language::Language::of(p.ledger.document()).say(default_title).to_string());
            // A new folder for it: added first, in the same transaction.
            let (folder, mut before) = match &params.new_folder {
                Some(_) if params.folder.is_some() || params.after.is_some() => {
                    return Err(CmdError::input("`new_folder` makes the page's folder; leave out `folder` and `after`"));
                }
                Some(f) => {
                    let (id, op) =
                        ecad_electrical::pages::commands::page_types::plan_new_folder(p.ledger.document(), &mut p.ids, &f.name, f.start.as_deref())?;
                    (Some(id), vec![op])
                }
                None => (params.folder, Vec::new()),
            };
            before.extend(made.flatten());
            let (id, number, add) = crate::pages::commands::sheets::new_page_ops_at(p, title, params.number, folder, params.after, &before)?;
            let mut ops = before;
            ops.extend(add);
            rules::stamp_new_page(&mut ops, &kind, page_type.as_ref());
            p.apply_edit(pg, Newpage::ID, "New page", ops)?;
            p.pages.entry(id).or_default();
            Ok((id, number))
        })?;
        let document = open(s, page)?;
        Ok(NewpageReply { page, document, number })
    }
}

/// `newpage {location}`: the location's panel layout page, opened (made first when it has none).
fn panel_page(params: NewpageParams, location: &str, s: &mut Session) -> Result<NewpageReply, CmdError> {
    if params.generated.is_some() || params.strip.is_some() || params.style.is_some() || params.report.is_some() || params.new_report.is_some() {
        return Err(CmdError::input("`location` is for a panel layout page; leave out `generated`, `report`, `strip` and `style`"));
    }
    let detail = match (params.rail, params.rails.clone(), params.area, params.views, params.plate) {
        (None, None, None, None, None) => None,
        (None, None, None, None, Some(plate)) => Some(panel_rules::DetailOf::Plate(plate)),
        (Some(r), None, None, None, None) => Some(panel_rules::DetailOf::Rail(r)),
        (None, Some(rails), None, None, None) => Some(panel_rules::DetailOf::Rails(rails.0)),
        (None, None, Some(a), None, None) => Some(panel_rules::DetailOf::Area { lo: a.lo, hi: a.hi }),
        (None, None, None, Some(v), None) => Some(panel_rules::DetailOf::Views(v)),
        _ => return Err(CmdError::input("give one of `rail`, `rails`, `area`, `views` and `plate`")),
    };
    let (page, number) = in_project(s, |p, pg, _| {
        let doc = p.ledger.document();
        match panel_rules::plan_panel_page(doc, &mut p.ids, location, params.ty.as_deref(), detail.clone())? {
            panel_rules::PanelPage::Open(page) => Ok((page, ecad_model::document::book::Book::of(doc).number(doc, page))),
            panel_rules::PanelPage::New { mut ops, kind, page_type, title, scale } => {
                let title = params.title.unwrap_or(title);
                let echo = format!("({title}, 1:{})", scale.trim_start_matches("1:"));
                let (id, number, mut add) =
                    crate::pages::commands::sheets::new_page_ops_at(p, title, params.number, params.folder, params.after, &[])?;
                panel_rules::stamp_panel_page(&mut add, kind, &page_type);
                ops.extend(add);
                p.apply_edit(pg, Newpage::ID, "New page", ops)?;
                p.pages.entry(id).or_default();
                pg.echo(format!("Added page {number} {echo}."));
                Ok((id, number))
            }
        }
    })?;
    let document = open(s, page)?;
    Ok(NewpageReply { page, document, number })
}

/// Deletes the enclosure of a location with its footprints, its rails, trunking, cut-outs and dimensions, and
/// its panel layout page, in one transaction (`{location}`). The devices and their locations stay.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DeleteenclosureParams {
    /// The location, by its tag (`+CP1`).
    pub location: String,
}

/// What `deleteenclosure` did.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct DeleteenclosureReply {
    /// What was done, in words.
    pub message: String,
}
impl Reply for DeleteenclosureReply {}

/// `deleteenclosure`: deletes an enclosure and its panel layout.
pub enum Deleteenclosure {}
impl Request for Deleteenclosure {
    const ID: &'static str = "deleteenclosure";
    type Params = DeleteenclosureParams;
    type Reply = DeleteenclosureReply;
}

impl Command for Deleteenclosure {
    fn run(params: DeleteenclosureParams, s: &mut Session) -> Result<DeleteenclosureReply, CmdError> {
        in_project(s, |p, pg, active| {
            let plan = panel_rules::plan_delete_enclosure(p.ledger.document(), &params.location, active)?;
            // The next page opens only once the enclosure is gone: a refused edit leaves the view as it was.
            p.apply_edit(pg, Deleteenclosure::ID, "Delete enclosure", plan.ops)?;
            if let Some(to) = plan.show {
                p.open_page(pg, to).map_err(CmdError::from)?;
            }
            pg.echo(plan.message.clone());
            Ok(DeleteenclosureReply { message: plan.message })
        })
    }
}

/// Opens a page, or brings it to the front. A report page of several sheets shows one sheet at a
/// time; `sheet` picks it (past the last shows the last), and the reply then says the sheet shown
/// and how many there are. Display only: nothing is recorded.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct OpenpageParams {
    /// The page.
    pub page: PageId,
    /// The sheet to show, 1 for the first (default: the one it showed last).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sheet: Option<std::num::NonZeroUsize>,
}

/// The page `openpage` opened.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct OpenpageReply {
    /// The page.
    pub page: PageId,
    /// The drawing document that shows it.
    pub document: u64,
    /// With `sheet`: the sheet shown, 1 for the first.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sheet: Option<usize>,
    /// With `sheet`: how many sheets the page has.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sheets: Option<usize>,
}
impl Reply for OpenpageReply {}

/// `openpage`: open a page.
pub enum Openpage {}
impl Request for Openpage {
    const ID: &'static str = "openpage";
    type Params = OpenpageParams;
    type Reply = OpenpageReply;
}

impl Command for Openpage {
    fn run(params: OpenpageParams, s: &mut Session) -> Result<OpenpageReply, CmdError> {
        let page = params.page;
        match params.sheet {
            None => Ok(OpenpageReply { page, document: open(s, page)?, sheet: None, sheets: None }),
            // Show sheet `n` (1-based) of the page.
            Some(n) => in_any_page(s, |p, pg| {
                p.set_sheet(pg, page, n.get().saturating_sub(1), true);
                let document = p.open_page(pg, page).map_err(CmdError::from)?;
                let (shown, sheets) = p.shown_sheet(page);
                Ok(OpenpageReply { page, document, sheet: Some(shown + 1), sheets: Some(sheets) })
            }),
        }
    }
}

/// A read-only snapshot of the project, as it is or at step `seq`.
#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct EcadinspectParams {
    /// The step to show the project at (default: as it is).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seq: Option<u64>,
}

/// `ecadinspect`'s answer: the debugger's snapshot of the project, in the inspector's own format
/// (`format`: `ecad-inspect/2`), which the inspector page reads. It is that format's JSON, not a
/// command reply's: its `document` and `transactions` are the project file's own serialisation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(transparent)]
pub struct InspectSnapshot(pub Value);
impl Reply for InspectSnapshot {}

/// `ecadinspect`: a read-only snapshot of the project.
pub enum Ecadinspect {}

impl Request for Ecadinspect {
    const ID: &'static str = "ecadinspect";
    type Params = EcadinspectParams;
    type Reply = InspectSnapshot;
}

impl Command for Ecadinspect {
    fn run(params: EcadinspectParams, s: &mut Session) -> Result<InspectSnapshot, CmdError> {
        in_any_page(s, |p, pg| p.snapshot(&pg.as_ref(), params.seq).map(InspectSnapshot).map_err(CmdError::from))
    }
}
