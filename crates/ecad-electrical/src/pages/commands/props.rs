//! The generic property and revision commands: `pageprops`, `projectprops` and `revision`. Their
//! rules are [`super::sheets`]; issuing a revision may Finalise numbering as a transaction of its
//! own first, so `issuerevision` stays the engine's.

use std::collections::BTreeMap;

use ecad_model::document::book::Book;
use ecad_model::objects::panel::{FaceCorner, PanelView, Scale, Shows, ViewSet};
use ecad_model::{Document, Op, PageId};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use super::sheets::{
    PROJECT_KEYS, PageChange, PageReply, ProjectChange, ProjectReply, PropsPlan, ReferenceStyleWord, RevisionFields, page_props, page_reply,
    page_title, project_props, project_reply, proposal_mode, release_line_refusal, revision_fields, revision_ops,
};
use crate::commands::input::nullable;
use crate::commands::run::{Cx, Generic, Outcome, Pages, Reply, Request, Slot, State};
use crate::error::CmdError;
use crate::pages::generated;
use crate::releases::revisions;

use crate::symbols::proposals;
use crate::views::Views;

/// A page's properties: each given field is set (null clears it) in one transaction; no fields reads the current
/// values.
#[derive(Serialize, Deserialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
pub struct PagepropsParams {
    /// The page (default: the active page).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page: Option<PageId>,
    /// The page number: 1 to 12 letters, digits or _ (null: back to the book position).
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub number: Option<Option<String>>,
    /// The page title: 1 to 200 characters.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub title: Option<Option<String>>,
    /// The page's function (=…), or null for the project's.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub function: Option<Option<String>>,
    /// The page's location (+…), or null for the project's.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub location: Option<Option<String>>,
    /// The page's sheet ("A3", "A2 12x8"…), or null (or "project") for the project's.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub sheet: Option<Option<String>>,
    /// A panel layout page's scale (`1:4`): nothing stored moves, the page redraws.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scale: Option<Scale>,
    /// The views a panel layout page shows, whole faces of its enclosure: `plate`, and `door`, `left`, `right`, `top` and `bottom` each
    /// with `-outside` or `-inside`, and `back-outside`; and `depth-left` and `depth-right`, the cabinet cut open from that side. They stand in a fixed order whatever the order here. When they no longer fit at the
    /// page's scale it steps to the next one at which they do, and says so.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub views: Option<ViewSet>,
    /// Views to add to those the page shows.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub show: Option<ViewSet>,
    /// Views to take off the page. What is on them stays on the enclosure.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hide: Option<ViewSet>,
    /// Whether a panel layout page prints its cable-entry list (`shown` or `hidden`; a rail's detail page starts
    /// hidden): nothing stored moves, the page redraws.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cable_entry: Option<ecad_model::objects::panel::CableEntry>,
    /// How a panel layout page draws the devices that have a picture from 3D: `automatic` (their lines down to 1:5, outlines
    /// alone at a smaller scale), `on` (always their lines) or `off` (outlines alone).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device_detail: Option<ecad_model::objects::panel::DeviceDetail>,
    /// The corner the holes of a panel layout page are dimensioned from (`bottom-left`, `bottom-right`, `top-left` or `top-right`), or
    /// null for a page that does not dimension them. It works while the page shows one view: the face is then drawn with its holes
    /// alone, each with its place across and up from that corner, its size and its device's tag. The page of a fitted plate always has
    /// one.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub holes_from: Option<Option<FaceCorner>>,
    /// What a new function or location does to the page's device symbols: propose (default),
    /// move or keep.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proposal: Option<proposals::ProposalWord>,
    /// The page's user fields.
    #[schemars(description = crate::user_fields::given_help("The page's user fields"))]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user: Option<crate::user_fields::Given>,
    /// Refused: a page's kind is set when it is made.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub generated: Option<Option<Value>>,
    /// Refused for `text.` keys (Text styles); page properties are fields of their own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub props: Option<Map<String, Value>>,
}

/// The project's properties and settings: each given field is set in one transaction; no fields reads everything.
#[derive(Serialize, Deserialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
pub struct ProjectpropsParams {
    /// The project title (null clears).
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub title: Option<Option<String>>,
    /// The drawing number (null clears).
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub drawing_number: Option<Option<String>>,
    /// The project number (null clears).
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub project_number: Option<Option<String>>,
    /// The customer (null clears).
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub customer: Option<Option<String>>,
    /// The site it is built for or stands at (null clears).
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub site: Option<Option<String>>,
    /// The company that makes the drawing (null clears).
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub company: Option<Option<String>>,
    /// Its small print in the title block, as whose property the drawing is (null clears; blank prints no line).
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub notice: Option<Option<String>>,
    /// The status, any text (null clears).
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub status: Option<Option<String>>,
    /// The project's function (=…; null clears).
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub function: Option<Option<String>>,
    /// The project's location (+…; null clears).
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub location: Option<Option<String>>,
    /// The sheet: "A3", "A2 12x8"…
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub sheet: Option<Option<String>>,
    /// The page-number step, 1 to 1000.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub page_number_step: Option<Option<u64>>,
    /// How cross-references are written.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub reference_style: Option<Option<ReferenceStyleWord>>,
    /// Where contact tables go by default.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub contact_mirror: Option<Option<ecad_model::ContactMirror>>,
    /// Digits of a tag's number, 1 to 6.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub tag_padding: Option<Option<u64>>,
    /// Tag prefixes by symbol: a prefix, or null for the built-in one.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub tag_prefixes: Option<Option<BTreeMap<String, Option<String>>>>,
    /// How label colours are written: code2 (BN, BU, GN/YE), code3 (BRN, BLU, GRN/YEL) or name
    /// (Brown, Blue, Green/Yellow).
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub colour_style: Option<Option<ecad_model::geometry::colour::ColourWords>>,
    /// Wire label height in mm, 0.5 to 10.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub label_height: Option<Option<f64>>,
    /// Whether tags have a leading `-`.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub tag_dash: Option<Option<bool>>,
    /// Upper or typed: whether tags keep the case they are typed in.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub tag_case: Option<Option<ecad_model::naming::tag::Case>>,
    /// The revision table's columns ("rev, date, ecr:ECR@20, description"), or null for the
    /// built-in ones.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub revision_columns: Option<Option<String>>,
    /// The revisions page's own columns, written as `revision_columns`; "same" (or null) uses the title block's.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub revision_page_columns: Option<Option<String>>,
    /// How the pending revision shows: star (`D*`), draft (`E (draft)`) or off.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub revision_pending: Option<Option<revisions::PendingStyle>>,
    /// The revision scheme: `{stages: [..]}`, one to four stages in order, each `{kind: "numbers", prefix?: "P",
    /// width?: 2, start?: 1}` (P01, P02 …) or `{kind: "letters", prefix?, dash_first?: true, skip?: "IO"}` (–, A, B …,
    /// never I or O). The default is one stage of numbers from 1. Refused once a revision is issued, and when two
    /// stages could spell the same rev.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rev_scheme: Option<ecad_model::RevScheme>,
    /// Provisional tags until Finalise.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub provisional: Option<Option<bool>>,
    /// Free properties: key: value, or null to clear.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub props: Option<BTreeMap<String, Option<String>>>,
    /// What a new function or location does to the device symbols: propose (default), move or
    /// keep.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub proposal: Option<Option<proposals::ProposalWord>>,
}

/// Sets the pending revision's fields, and its custom fields by name. An issued row is refused.
#[derive(Serialize, Deserialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
pub struct RevisionParams {
    /// The rev (null clears).
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub rev: Option<Option<String>>,
    /// The date (null clears).
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub date: Option<Option<String>>,
    /// The description (null clears).
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub description: Option<Option<String>>,
    /// Who drew it (null clears).
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub drawn: Option<Option<String>>,
    /// Who checked it (null clears).
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub checked: Option<Option<String>>,
    /// Who approved it (null clears).
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub approved: Option<Option<String>>,
    /// Any field by name, such as `drawn_date`, `checked_date` and `approved_date` (`YYYY-MM-DD`) or a custom one: text,
    /// or null to clear.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fields: Option<BTreeMap<String, Option<String>>>,
    /// The revision row meant; refused unless it is the pending one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub n: Option<u64>,
    /// Start the scheme's next stage at this issue: the pending row's rev becomes that stage's first (`P03` then
    /// `A`). Refused when the scheme has no stage after the newest issue's, or with `rev` given too.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_stage: Option<bool>,
}

impl ProjectpropsParams {
    /// Set project field `name` of [`PROJECT_KEYS`] (none: clear it); false when it is not one.
    pub fn set_field(&mut self, name: &str, value: Option<String>) -> bool {
        let slot = match name {
            crate::pages::frames::TITLE => &mut self.title,
            crate::pages::frames::DRAWING_NUMBER => &mut self.drawing_number,
            crate::pages::frames::PROJECT_NUMBER => &mut self.project_number,
            crate::pages::frames::CUSTOMER => &mut self.customer,
            crate::pages::frames::SITE => &mut self.site,
            crate::pages::frames::COMPANY => &mut self.company,
            crate::pages::frames::NOTICE => &mut self.notice,
            crate::pages::frames::STATUS => &mut self.status,
            ecad_model::document::book::FUNCTION_KEY => &mut self.function,
            ecad_model::document::book::LOCATION_KEY => &mut self.location,
            _ => return false,
        };
        *slot = Some(value);
        true
    }

    /// Whether no field is given (`projectprops` then only reads).
    pub fn is_empty(&self) -> bool {
        let fields = [
            &self.title,
            &self.drawing_number,
            &self.project_number,
            &self.customer,
            &self.site,
            &self.company,
            &self.notice,
            &self.status,
            &self.function,
            &self.location,
        ];
        fields.iter().all(|f| f.is_none())
            && self.sheet.is_none()
            && self.page_number_step.is_none()
            && self.reference_style.is_none()
            && self.contact_mirror.is_none()
            && self.tag_padding.is_none()
            && self.tag_prefixes.is_none()
            && self.colour_style.is_none()
            && self.label_height.is_none()
            && self.tag_dash.is_none()
            && self.tag_case.is_none()
            && self.revision_columns.is_none()
            && self.revision_page_columns.is_none()
            && self.revision_pending.is_none()
            && self.rev_scheme.is_none()
            && self.provisional.is_none()
            && self.props.is_none()
            && self.proposal.is_none()
    }
}

impl RevisionParams {
    /// The params setting one field by name: one of the six fields, else a custom field (none: clear it).
    pub fn one(name: &str, value: Option<String>) -> RevisionParams {
        let mut p = RevisionParams::default();
        let slot = match name {
            "rev" => &mut p.rev,
            "date" => &mut p.date,
            "description" => &mut p.description,
            "drawn" => &mut p.drawn,
            "checked" => &mut p.checked,
            "approved" => &mut p.approved,
            custom => {
                p.fields = Some(BTreeMap::from([(custom.to_string(), value)]));
                return p;
            }
        };
        *slot = Some(value);
        p
    }

    fn fields(self) -> RevisionFields {
        revision_fields([self.rev, self.date, self.description, self.drawn, self.checked, self.approved], self.n, self.fields)
    }
}

/// `pageprops`: read or set a page's properties.
pub enum Pageprops {}
impl Request for Pageprops {
    const ID: &'static str = "pageprops";
    type Params = PagepropsParams;
    type Reply = PageReply;
}

/// `projectprops`: read or set the project's properties and settings.
pub enum Projectprops {}
impl Request for Projectprops {
    const ID: &'static str = "projectprops";
    type Params = ProjectpropsParams;
    type Reply = ProjectReply;
}

/// What `revision` did.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct RevisionReply {
    /// False when nothing changed.
    pub changed: bool,
    /// The pending revision's rev now.
    pub pending_rev: String,
}
impl Reply for RevisionReply {}

/// `revision`: set the pending revision's fields.
pub enum Revision {}
impl Request for Revision {
    const ID: &'static str = "revision";
    type Params = RevisionParams;
    type Reply = RevisionReply;
}

/// A plan's ops as one transaction `label`, with what it asks about kept as the conflicts waiting
/// when it moved nothing, and echoed after `first`. `answer` reads the reply from the document once it is committed.
fn props_outcome<R: 'static>(
    doc: &Document, label: &str, plan: PropsPlan, first: Option<String>, state: &mut Slot<'_>,
    answer: impl FnOnce(&Document, &mut Views) -> R + 'static,
) -> Outcome<R> {
    if plan.proposed.moved == 0
        && let Slot::Conflicts { set, .. } = state
    {
        **set = Some(plan.proposed.conflicts.clone());
    }
    let lines = first.into_iter().chain(proposals::conflict_words(doc, &plan.proposed.conflicts)).collect();
    Outcome::edit_then_derived(label, plan.ops, answer).echo_lines(lines)
}

impl Generic for Pageprops {
    const TITLE: &'static str = "Page Properties";
    const PAGES: Pages = Pages::ReadAnywhere;
    const STATE: State = State::Conflicts;

    fn check(p: &PagepropsParams, _registry: &ecad_model::registry::data::Registry) -> Result<(), CmdError> {
        if p.generated.is_some() {
            return Err(CmdError::refused(generated::KIND_FIXED));
        }
        // A page's `text.` keys are written by `showtext` only, also when asked
        // for as `props`.
        if p.props.as_ref().is_some_and(|o| o.keys().any(|k| ecad_model::look::is_reserved_key(k))) {
            return Err(CmdError::refused(ecad_model::look::RESERVED_KEY));
        }
        match &p.title {
            None => Ok(()),
            Some(t) => page_title(t.as_deref().unwrap_or_default()).map(|_| ()),
        }
    }

    fn run(p: PagepropsParams, cx: &mut Cx<'_>) -> Result<Outcome<PageReply>, CmdError> {
        let title = match p.title {
            None => None,
            Some(t) => Some(page_title(t.as_deref().unwrap_or_default())?),
        };
        let mut change = PageChange { number: p.number, title, function: p.function, location: p.location, sheet: p.sheet, mode: Default::default() };
        let doc = cx.doc;
        let page = p.page.or(cx.page).ok_or(CmdError::input("`page` (hex id) is required: no page is shown"))?;
        if !doc.pages().contains_key(&page) {
            return Err(CmdError::NotFound(ecad_model::Noun::Page));
        }
        let views = views_asked(doc, page, p.views, p.show, p.hide)?;
        let asked = Asked { views, holes_from: p.holes_from };
        let scale = p.scale.map(|s| panel_scale(doc, page, s, asked)).transpose()?;
        let (scale, stepped) =
            if scale.is_none() && (views.is_some() || p.holes_from.is_some()) { step_for(doc, page, asked) } else { (scale, None) };
        let on_panel = doc.pages().get(&page).is_some_and(|x| x.kind.enclosure().is_some());
        if p.cable_entry.is_some() && !on_panel {
            return Err(CmdError::refused(CABLE_ENTRY_PANEL_ONLY));
        }
        if p.device_detail.is_some() && !on_panel {
            return Err(CmdError::refused(DEVICE_DETAIL_PANEL_ONLY));
        }
        if let Some(corner) = p.holes_from {
            let kind = doc.pages().get(&page).map(|x| x.kind);
            if kind.and_then(ecad_model::PageKind::plate).is_some() {
                corner.ok_or(CmdError::refused(PLATE_CORNER))?;
            } else if !kind.is_some_and(|k| shows_whole(&k)) {
                return Err(CmdError::refused(VIEWS_WHOLE_ONLY));
            }
        }
        let view = ViewChange { views, scale, cable_entry: p.cable_entry, device_detail: p.device_detail, holes_from: p.holes_from };
        let look = cx.look;
        // A panel layout page's answer names the notes it has no room for.
        let with_notes = move |doc: &Document, r: PageReply| PageReply { notes_not_shown: crate::panel::notes::page_words(doc, page, look), ..r };
        if !change.writes() && !view.writes() && p.user.is_none() {
            return Ok(Outcome::answer(with_notes(doc, page_reply(doc, Book::of(doc), page, cx.derived.reports_of(doc, page)))));
        }
        change.mode = proposal_mode(p.proposal);
        // A typed number may be one of the sheets a report page has now.
        let sheets = if change.number.is_some() { cx.derived.page_reports(doc) } else { cx.derived.last_reports() };
        let mut plan = if change.writes() { page_props(doc, cx.ids, page, &change, sheets)? } else { PropsPlan::default() };
        if view.writes() {
            with_page(doc, page, &mut plan.ops, |x| view.set(x));
        }
        if let Some(given) = &p.user {
            let mut user = doc.pages().get(&page).map(|x| x.user.clone()).unwrap_or_default();
            crate::user_fields::set_all(doc, ecad_model::objects::fields::Object::Page, &mut user, given)?;
            with_page(doc, page, &mut plan.ops, |x| x.user = user);
        }
        if plan.ops.is_empty() {
            let reply = PageReply { changed: Some(false), ..page_reply(doc, Book::of(doc), page, cx.derived.reports_of(doc, page)) };
            return Ok(Outcome::answer(with_notes(doc, reply)));
        }
        Ok(props_outcome(doc, "Page properties", plan, stepped, &mut cx.state, move |doc, views| {
            with_notes(doc, PageReply { changed: Some(true), ..page_reply(doc, Book::of(doc), page, views.reports_of(doc, page)) })
        }))
    }
}

/// The refusal of a scale on a page that is not a panel layout.
pub const SCALE_PANEL_ONLY: &str = "Only a panel layout page has a scale.";

/// The refusal of `views`, `show` or `hide` on a page that does not show whole faces.
pub const VIEWS_WHOLE_ONLY: &str = "Only a panel layout page of whole faces has views to choose; this page is not one.";

/// The refusal to take the dimensions off the page of a fitted plate.
pub const PLATE_CORNER: &str = "The page of a fitted plate is its drilling drawing: give the corner its holes are measured from.";

/// The refusal to take the last view off a page.
pub const LAST_VIEW: &str = "A panel layout page shows at least one view.";

/// The views `page` gets: `views`, else its own, with those to `show` and without those to `hide`; `None` when none is given.
fn views_asked(
    doc: &Document, page: PageId, views: Option<ViewSet>, show: Option<ViewSet>, hide: Option<ViewSet>,
) -> Result<Option<ViewSet>, CmdError> {
    if views.is_none() && show.is_none() && hide.is_none() {
        return Ok(None);
    }
    let Some(ecad_model::PageKind::PanelLayout { enclosure, view, .. }) = doc.pages().get(&page).map(|x| x.kind) else {
        return Err(CmdError::refused(VIEWS_WHOLE_ONLY));
    };
    let now = view.views().ok_or(CmdError::refused(VIEWS_WHOLE_ONLY))?;
    let mut views = views.unwrap_or(now);
    views = show.iter().flat_map(|s| s.iter()).fold(views, |set, v| set.with(v, true));
    views = hide.iter().flat_map(|s| s.iter()).fold(views, |set, v| set.with(v, false));
    if views.is_empty() {
        return Err(CmdError::refused(LAST_VIEW));
    }
    for face in views.iter().filter(|v| !now.has(*v)).filter_map(ecad_model::objects::panel::View::face) {
        crate::panel::commands::has_face(doc, enclosure, face)?;
    }
    Ok(Some(views))
}

/// What is asked of a page's view that changes the room it takes.
#[derive(Clone, Copy)]
struct Asked {
    views: Option<ViewSet>,
    holes_from: Option<Option<FaceCorner>>,
}

impl Asked {
    /// `view` as it will be.
    fn on(self, view: PanelView) -> PanelView {
        let view = self.views.map_or(view, |v| with_views(view, v));
        PanelView { holes_from: self.holes_from.unwrap_or(view.holes_from), ..view }
    }
}

/// Whether a page is a panel layout page of whole faces.
fn shows_whole(kind: &ecad_model::PageKind) -> bool {
    matches!(kind, ecad_model::PageKind::PanelLayout { view, .. } if view.views().is_some())
}

/// The scale `page` steps to so that what is `asked` fits it, with what is said: none while it fits at its own.
fn step_for(doc: &Document, page: PageId, asked: Asked) -> (Option<Scale>, Option<String>) {
    let Some(ecad_model::PageKind::PanelLayout { enclosure, scale, view }) = doc.pages().get(&page).map(|x| x.kind) else { return (None, None) };
    let Some(enc) = doc.enclosures().get(&enclosure) else { return (None, None) };
    let view = asked.on(view);
    if crate::panel::layout::fits_at(doc, page, enc, scale, view) {
        return (None, None);
    }
    let word = |s: Scale| ecad_model::Word::word(s);
    match crate::panel::layout::scale_that_fits(doc, page, enc, view) {
        Some(s) => (Some(s), Some(format!("The page is now at {}: the views do not fit at {}.", word(s), word(scale)))),
        None => (None, Some("The views do not fit the page at any scale. Choose a larger sheet, or put some of them on a page of their own.".into())),
    }
}

/// `view` with the whole faces `views`.
fn with_views(view: PanelView, views: ViewSet) -> PanelView {
    match view.shows {
        Shows::Whole { overview, .. } => PanelView { shows: Shows::Whole { views, overview }, ..view },
        Shows::Part { .. } | Shows::Plate(_) => view,
    }
}

/// `scale` checked against `page`: a panel layout page's, at which what it shows (with what is `asked` with it) fits the drawing area
/// (else the refusal names the first scale that fits).
fn panel_scale(doc: &Document, page: PageId, scale: Scale, asked: Asked) -> Result<Scale, CmdError> {
    match doc.pages().get(&page).map(|x| x.kind) {
        Some(ecad_model::PageKind::PanelLayout { enclosure, view, .. }) => {
            let Some(enc) = doc.enclosures().get(&enclosure) else { return Ok(scale) };
            let view = asked.on(view);
            if crate::panel::layout::fits_at(doc, page, enc, scale, view) {
                return Ok(scale);
            }
            let w = |s: Scale| ecad_model::Word::word(s).to_string();
            Err(CmdError::refused(match crate::panel::layout::scale_that_fits(doc, page, enc, view) {
                Some(s) => format!("At {} the panel does not fit the page's drawing area; {} is the first scale at which it does.", w(scale), w(s)),
                None => format!("At {} the panel does not fit the page's drawing area, nor at any scale; choose a larger sheet.", w(scale)),
            }))
        }
        _ => Err(CmdError::refused(SCALE_PANEL_ONLY)),
    }
}

/// The refusal of `cable_entry` on a page that is not a panel layout.
pub const CABLE_ENTRY_PANEL_ONLY: &str = "Only a panel layout page has a cable-entry list.";

/// The refusal of `device_detail` on a page that is not a panel layout.
pub const DEVICE_DETAIL_PANEL_ONLY: &str = "Only a panel layout page has a device detail.";

/// What changes of how a panel layout page shows its enclosure: those given.
#[derive(Clone, Copy)]
struct ViewChange {
    views: Option<ViewSet>,
    scale: Option<Scale>,
    cable_entry: Option<ecad_model::objects::panel::CableEntry>,
    device_detail: Option<ecad_model::objects::panel::DeviceDetail>,
    holes_from: Option<Option<FaceCorner>>,
}

impl ViewChange {
    fn writes(&self) -> bool {
        self.views.is_some() || self.scale.is_some() || self.cable_entry.is_some() || self.device_detail.is_some() || self.holes_from.is_some()
    }

    fn set(&self, page: &mut ecad_model::Page) {
        if let ecad_model::PageKind::PanelLayout { scale, view, .. } = &mut page.kind {
            *scale = self.scale.unwrap_or(*scale);
            *view = self.views.map_or(*view, |v| with_views(*view, v));
            view.cable_entry = self.cable_entry.unwrap_or(view.cable_entry);
            view.device_detail = self.device_detail.unwrap_or(view.device_detail);
            view.holes_from = self.holes_from.unwrap_or(view.holes_from);
        }
    }
}

/// `ops` with `page` changed by `set` too: in the page's own `ModifyPage` when they hold one, else in one of its own.
fn with_page(doc: &Document, page: PageId, ops: &mut Vec<Op>, set: impl FnOnce(&mut ecad_model::Page)) {
    for op in ops.iter_mut() {
        if let Op::ModifyPage { id, after, .. } = op
            && *id == page
        {
            set(after);
            return;
        }
    }
    let Some(before) = doc.pages().get(&page).cloned() else { return };
    let mut after = before.clone();
    set(&mut after);
    if after != before {
        ops.push(Op::ModifyPage { id: page, before, after });
    }
}

impl Generic for Projectprops {
    const TITLE: &'static str = "Project Properties";
    const PAGES: Pages = Pages::ReadAnywhere;
    const STATE: State = State::Conflicts;

    fn run(p: ProjectpropsParams, cx: &mut Cx<'_>) -> Result<Outcome<ProjectReply>, CmdError> {
        let doc = cx.doc;
        let registry = cx.registry;
        if p.is_empty() {
            return Ok(Outcome::answer(project_reply(doc, registry)));
        }
        let given = [p.title, p.drawing_number, p.project_number, p.customer, p.site, p.company, p.notice, p.status, p.function, p.location];
        let fields = PROJECT_KEYS.into_iter().zip(given).filter_map(|(k, v)| v.map(|v| (k, v))).collect();
        let mut change = ProjectChange {
            fields,
            props: p.props.map(|m| m.into_iter().collect()).unwrap_or_default(),
            provisional: p.provisional.flatten(),
            sheet: p.sheet.flatten(),
            page_number_step: p.page_number_step.flatten(),
            reference_style: p.reference_style.flatten().map(ReferenceStyleWord::style),
            contact_mirror: p.contact_mirror.flatten(),
            tag_padding: p.tag_padding.flatten(),
            tag_prefixes: p.tag_prefixes.flatten().map(|m| m.into_iter().collect()).unwrap_or_default(),
            colour_style: p.colour_style.flatten(),
            label_height: p.label_height.flatten(),
            revision_columns: p.revision_columns,
            revision_page_columns: p.revision_page_columns,
            revision_pending: p.revision_pending.flatten(),
            rev_scheme: p
                .rev_scheme
                .map(|s| ecad_model::RevScheme::new(s.stages).map_err(|e| CmdError::refused(format!("The revision scheme is refused: {e}."))))
                .transpose()?,
            tag_dash: p.tag_dash.flatten(),
            tag_case: p.tag_case.flatten(),
            mode: Default::default(),
        };
        change.mode = proposal_mode(p.proposal.flatten());
        let plan = project_props(doc, cx.ids, &change)?;
        if plan.ops.is_empty() {
            return Ok(Outcome::answer(ProjectReply { changed: Some(false), ..project_reply(doc, registry) }));
        }
        let message = plan.message.clone();
        Ok(props_outcome(doc, "Project properties", plan, None, &mut cx.state, move |doc, _| {
            let narrowed = revisions::widths(&revisions::columns(doc), revisions::A3_TABLE_MM).1.then(|| revisions::NARROWED.to_string());
            ProjectReply { changed: Some(true), narrowed, message, ..project_reply(doc, registry) }
        }))
    }
}

impl Generic for Revision {
    const TITLE: &'static str = "Revision";

    fn run(p: RevisionParams, cx: &mut Cx<'_>) -> Result<Outcome<RevisionReply>, CmdError> {
        let next_stage = p.next_stage.unwrap_or(false);
        if next_stage && p.rev.is_some() {
            return Err(CmdError::refused("Give the rev or the next stage, not both."));
        }
        let mut f = p.fields();
        if next_stage {
            let rev = revisions::next_stage_rev(cx.doc)?;
            f.standard.insert(0, ("rev", Some(rev)));
        }
        if let Some(r) = release_line_refusal(cx.off_release_line.as_deref(), false) {
            return Err(CmdError::refused(r));
        }
        let doc = cx.doc;
        let ops = revision_ops(doc, &f)?;
        if ops.is_empty() {
            return Ok(Outcome::answer(RevisionReply { changed: false, pending_rev: revisions::pending_rev(doc) }));
        }
        let label = revisions::step_words(doc, &f.standard, &ops);
        Ok(Outcome::edit_then(label, ops, |doc| RevisionReply { changed: true, pending_rev: revisions::pending_rev(doc) }))
    }
}
