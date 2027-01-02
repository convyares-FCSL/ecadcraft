//! `duplicatepage`: a page once more, right after itself, opened. What is on it is copied by the rules of a paste
//! ([`crate::translate`]): each device takes the next free tag and keeps its parts, and the wires, texts and images come
//! along. A page ECAD draws from the project is one more view of the same thing.

use std::collections::BTreeMap;

use ecad_canvas::Session;
use ecad_canvas::doc::{Drawing, Entity, Handle};
use ecad_canvas::ext::{Provenance, Source};
use ecad_electrical::CmdError;
use ecad_electrical::commands::run::{Reply, Request};
use ecad_electrical::pages::page_types;
use ecad_electrical::symbols::proposals;
use ecad_model::{Op, Page, PageId, PageKind, Subject};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::ProjectError;
use crate::commands::in_project;
use crate::commands::input::{Command, Typed};
use crate::convert::{entity_for, marker_entity};
use crate::project::{ClipSnapshot, HandleMap, Project};
use crate::translate::{ClipPage, Ctx, translate};

pub(crate) const TYPED: &[Typed] = &[Typed::of::<Duplicatepage>()];

/// Copies a page with what is drawn on it, right after the original, under the next free number, and opens it.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DuplicatepageParams {
    /// The page to copy (default: the page shown).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page: Option<PageId>,
}

/// The page `duplicatepage` made and opened.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct DuplicatepageReply {
    /// The new page.
    pub page: PageId,
    /// The drawing document that shows it.
    pub document: u64,
    /// Its number.
    pub number: String,
    /// What was done, and what of the page was not copied.
    pub message: String,
}
impl Reply for DuplicatepageReply {}

/// `duplicatepage`: a page once more, opened.
pub enum Duplicatepage {}
impl Request for Duplicatepage {
    const ID: &'static str = "duplicatepage";
    type Params = DuplicatepageParams;
    type Reply = DuplicatepageReply;
}

impl Command for Duplicatepage {
    fn run(params: DuplicatepageParams, s: &mut Session) -> Result<DuplicatepageReply, CmdError> {
        in_project(s, |p, pg, active| {
            let of = params.page.unwrap_or(active);
            let doc = p.ledger.document();
            let source = doc.pages().get(&of).cloned().ok_or(CmdError::NotFound(ecad_model::Noun::Page))?;
            if matches!(source.kind, PageKind::PanelLayout { .. }) {
                return Err(CmdError::refused(page_types::LAYOUT_ONCE));
            }
            let from = ecad_model::document::book::Book::of(doc).number(doc, of);
            let left = page_types::not_copied(doc, of);
            let (page, number, mut ops) = super::sheets::new_page_ops_at(p, source.title.to_string(), None, None, Some(of), &[])?;
            for op in &mut ops {
                if let Op::AddPage { page, .. } = op {
                    *page = Page { number: page.number.clone(), folder: page.folder, ..source.clone() };
                }
            }
            let ops = pasted(p, of, page, ops).map_err(CmdError::from)?;
            p.apply_edit(pg, Duplicatepage::ID, "Duplicate page", ops)?;
            p.pages.entry(page).or_default();
            let document = p.open_page(pg, page).map_err(CmdError::from)?;
            let mut message = format!("Page {from} copied to page {number}");
            if !left.is_empty() {
                message.push_str(&format!("; not copied: {}", left.join(", ")));
            }
            message.push('.');
            pg.echo(message.clone());
            Ok(DuplicatepageReply { page, document, number, message })
        })
    }
}

/// `add`, which makes `page`, and the ops that paste everything on page `of` in its place there.
fn pasted(p: &mut Project, of: PageId, page: PageId, add: Vec<Op>) -> Result<Vec<Op>, ProjectError> {
    let files = p.images_on(of);
    let doc = p.ledger.document();
    let mut map = HandleMap::default();
    let mut drawn: Vec<Entity> = Vec::new();
    let next = |drawn: &[Entity]| Handle(drawn.len() as u64 + 1);
    // The lines of a cable's slash, an arrow or a location box mean nothing without it.
    let kept = |i| {
        doc.representation_of_item(i)
            .is_none_or(|(_, r)| matches!(r.subject, Subject::Device(_) | Subject::Route(_)) || r.role == ecad_model::Role::SingleLine)
    };
    for (id, item) in doc.items_on(of).filter(|(id, _)| kept(*id)) {
        let h = next(&drawn);
        drawn.push(entity_for(doc, Some(id), item, h).ok_or(ProjectError::refused("an item of the page cannot be drawn"))?);
        map.insert_item(id, h);
    }
    for (rep, r) in doc.representations_on(of).filter(|(_, r)| r.form == ecad_model::Form::Drawn && matches!(r.subject, Subject::Device(_))) {
        for (point, at) in &r.connection_points {
            let h = next(&drawn);
            drawn.push(marker_entity(*at, h));
            map.insert_marker(rep, *point, h);
        }
    }
    for (id, placed) in ecad_electrical::images::on_page(doc, of) {
        let h = next(&drawn);
        drawn.push(crate::images::draw::entity(doc, placed, h, &files).ok_or(ProjectError::refused("an image of the page cannot be drawn"))?);
        map.insert_image(id, h);
    }
    let clips = BTreeMap::from([(0, ClipSnapshot { source: ClipPage::of(doc, of), page: of, map, symbols: Vec::new() })]);
    let copied = |e: &Entity| Provenance { new: e.handle, source: Source::Clipboard { serial: 0, handle: e.handle }, batch: 0 };
    let provenance: Vec<Provenance> = drawn.iter().map(copied).collect();
    let empty = crate::project::base_drawing();
    let mut now = Drawing::clone(&empty);
    drawn.into_iter().for_each(|e| now.model.push(e));
    p.indexes.tag_high.catch_up(&p.ledger);
    let t = translate(&mut Ctx {
        grab: false,
        ledger: &mut p.ledger,
        page,
        before: add,
        map: &HandleMap::default(),
        last: &empty,
        now: &now,
        provenance: &provenance,
        clips: &clips,
        ids: &mut p.ids,
        tol: p.tolerance,
        command: "duplicatepage",
        tags: &mut p.indexes.tag_high,
    })?;
    // A device with no location or function of its own takes the page's, as one pasted there does, in the same step.
    let arrived: Vec<proposals::Moved> =
        t.arrived.iter().map(|(device, rep)| proposals::Moved { device: *device, rep: *rep, before: [None, None] }).collect();
    let ids = &mut p.ids;
    let planned = p.ledger.with_applied(&t.ops, |doc| proposals::after_move(doc, ids, &arrived)).map_err(ProjectError::from)?;
    let mut ops = t.ops;
    ops.extend(planned.map_err(|e| ProjectError::refused(e.to_string()))?.ops);
    Ok(ops)
}
