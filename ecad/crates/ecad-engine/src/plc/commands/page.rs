//! `plcpage`: a new schematic page with every channel
//! of a slot not drawn yet as cells in rows, and the slot body after the last cell when the body is
//! drawn nowhere; or with a node's head, its CPU or bus coupler. One transaction.
//!
//! # Semantics
//! - The page goes after `after` (a page number as shown), else after the last page on which a slot
//!   of the same node (or the node) is drawn, else after the last schematic page, else at the end.
//! - Its title is `plc.page.title` with the slot's words filled in.
//! - Cells start `LEFT_MM` (ecad-electrical's PLC commands) from the left of the drawing area at 60 % of its height (outputs at
//!   180°, at 40 %); a row wider than the drawing area wraps into further rows `ROW_PITCH_MM`
//!   apart.
//!
//! The rules are [`ecad_electrical::plc::commands`]; this shim numbers the page (from the kept outputs)
//! and commits.
//!
//! Excludes: placing anything on an existing page (that is `plcchannels`).

use ecad_canvas::{CommandSpec, Session};
use ecad_electrical::CmdError;
use ecad_electrical::commands::run::{Reply, Request};
use ecad_electrical::plc::commands as rules;
use ecad_electrical::plc::commands::title;
use ecad_model::document::book::{self, Book};
use ecad_model::{DeviceId, Op, Page, PageId};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::commands::input::{Command, typed};
use crate::commands::{in_any_page, plain_style};
use ecad_electrical::commands::input::TextOrNumber;
use ecad_electrical::plc::channels::first_number;

/// The command `plcpage`.
pub(crate) fn specs() -> Vec<CommandSpec> {
    vec![CommandSpec::new("plcpage", "Make Slot Page", typed::<Plcpage>).noundo()]
}

/// A new page with every channel of a PLC slot not drawn yet and the slot's body, or with a node's CPU or bus coupler.
/// One transaction.
#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PlcpageParams {
    /// The slot or the node: an ID or a tag.
    pub card: String,
    /// The page number the new page goes after (absent: after the node's last slot page).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<TextOrNumber>,
}

/// `plcpage`'s answer: the new page and what it shows.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct PlcpageReply {
    /// The new page.
    pub page: PageId,
    /// Its number.
    pub number: String,
    /// Its title.
    pub title: String,
    /// The slot or the node.
    pub card: DeviceId,
    /// Its tag.
    pub tag: String,
    /// The channels drawn on it, by number as shown.
    pub channels: Vec<u32>,
    /// Whether the slot's body is drawn on it too.
    pub body: bool,
    /// What to tell the person.
    pub message: String,
}
impl Reply for PlcpageReply {}

/// `plcpage`: a new page for a slot's channels or a node.
pub enum Plcpage {}
impl Request for Plcpage {
    const ID: &'static str = "plcpage";
    type Params = PlcpageParams;
    type Reply = PlcpageReply;
}

impl Command for Plcpage {
    fn run(params: PlcpageParams, s: &mut Session) -> Result<PlcpageReply, CmdError> {
        let after = params.after.map(|t| t.text());
        in_any_page(s, |p, pg| {
            if ecad_electrical::pages::generated::has_bom_page(p.ledger.document()) {
                p.reports();
            }
            let doc = p.ledger.document();
            let pc = rules::page_card(doc, &params.card)?;
            let book = Book::of(doc);
            let before = rules::after_page(doc, &book, pc.card, after.as_deref())?;
            let outputs = p.kept_reports();
            let position = before.and_then(|b| book.position(b)).map_or(book.order.len() + 1, |x| x + 1);
            let number = ecad_electrical::pages::commands::sheets::default_number(doc, &book, before, position, outputs);
            let title = title(doc, pc.card, pc.ty);
            let mut new_page = Page::new(ecad_electrical::pages::commands::sheets::page_title(&title)?);
            new_page.number = ecad_model::PageNo::parse(&number);
            new_page.folder = before.and_then(|b| book::folder_of(doc, b)).filter(|f| doc.folders().contains_key(f));
            let index = before.and_then(|b| doc.page_order().iter().position(|x| *x == b)).map_or(doc.page_order().len(), |i| i + 1);
            let id: PageId = p.ids.fresh();
            let mut ops = vec![Op::AddPage { id, page: new_page, index }];
            let style = plain_style(p);
            rules::plan_page_contents(&p.ledger, &mut p.ids, &mut p.indexes.tag_high, id, style, &pc, &mut ops)?;
            p.apply_edit(pg, "plcpage", "Make slot page", ops)?;
            p.pages.entry(id).or_default();
            let first = first_number(p.ledger.document(), pc.card);
            let message = rules::page_message(&number, &title, &pc.tag, first, &pc.missing);
            pg.echo(message.clone());
            Ok(PlcpageReply {
                page: id,
                number,
                title,
                card: pc.card,
                channels: pc.missing.iter().map(|i| i + first).collect(),
                tag: pc.tag,
                body: pc.body,
                message,
            })
        })
    }
}
