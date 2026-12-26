//! `plcpage`: a new schematic page with every channel
//! of a slot not drawn yet, its supplies and commons and, when it is drawn nowhere, its body; a CPU or bus coupler as any
//! other. What one sheet does not take goes on further pages after it. One transaction.
//!
//! # Semantics
//! - The page goes after `after` (a page number as shown), else after the last page on which a slot
//!   of the same node (or the node) is drawn, else after the last schematic page, else at the end.
//! - Its title is `plc.page.title` with the slot's words filled in; a further page's has its number after it.
//! - What stands where is `ecad_electrical::plc::commands::page`.
//!
//! The rules are [`ecad_electrical::plc::commands::page`]; this shim numbers the page (from the kept outputs)
//! and commits.
//!
//! Excludes: placing anything on an existing page (that is `plcchannels`).

use ecad_canvas::{CommandSpec, Session};
use ecad_electrical::CmdError;
use ecad_electrical::commands::run::{Reply, Request};
use ecad_electrical::plc::commands::page as rules;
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

/// A new page with every channel of a PLC slot not drawn yet and the slot's body, or with a node's CPU or bus coupler;
/// further pages take what one sheet does not. One transaction.
#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PlcpageParams {
    /// The slot or the node: an ID or a tag.
    pub slot: String,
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
    pub slot: DeviceId,
    /// Its tag.
    pub tag: String,
    /// The channels drawn, by number as shown, on it and on `further`.
    pub channels: Vec<u32>,
    /// The pages after it that take what does not fit on it, in order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub further: Vec<FurtherPage>,
    /// Whether the slot's body is drawn on it too.
    pub body: bool,
    /// What to tell the person.
    pub message: String,
}
impl Reply for PlcpageReply {}

/// A further page of a slot.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct FurtherPage {
    /// The page.
    pub page: PageId,
    /// Its number.
    pub number: String,
    /// The channels drawn on it, by number as shown.
    pub channels: Vec<u32>,
}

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
            let doc = p.ledger.document();
            let pc = rules::page_slot(doc, &params.slot)?;
            let book = Book::of(doc);
            let before = rules::after_page(doc, &book, pc.slot, after.as_deref())?;
            let id: PageId = p.ids.fresh();
            let sheets = rules::sheets(doc, id, &pc)?;
            let outputs = p.derived().page_reports(doc);
            let position = before.and_then(|b| book.position(b)).map_or(book.order.len() + 1, |x| x + 1);
            let title = rules::title(doc, pc.slot, pc.ty);
            let numbers = ecad_electrical::pages::commands::sheets::default_numbers(doc, &book, before, position, outputs, sheets.len());
            let folder = before.and_then(|b| book::folder_of(doc, b)).filter(|f| doc.folders().contains_key(f));
            let index = before.and_then(|b| doc.page_order().iter().position(|x| *x == b)).map_or(doc.page_order().len(), |i| i + 1);
            let style = plain_style(p);
            let first = first_number(doc, pc.slot);
            let mut used = ecad_electrical::devices::placing::labels_of(doc, pc.slot);
            let mut ops = Vec::new();
            let mut made = Vec::new();
            for (k, (sheet, number)) in sheets.iter().zip(&numbers).enumerate() {
                let page = if k == 0 { id } else { p.ids.fresh() };
                let mut new_page = Page::new(ecad_electrical::pages::commands::sheets::page_title(&rules::sheet_title(&title, k))?);
                new_page.number = ecad_model::PageNo::parse(number);
                new_page.folder = folder;
                ops.push(Op::AddPage { id: page, page: new_page, index: index + k });
                rules::plan_sheet(&p.ledger, &mut p.ids, &mut p.indexes.tag_high, page, &style, &pc, sheet, &mut used, &mut ops)?;
                made.push(FurtherPage { page, number: number.clone(), channels: sheet.channels.iter().map(|i| i + first).collect() });
            }
            p.apply_edit(pg, "plcpage", "Make slot page", ops)?;
            for m in &made {
                p.pages.entry(m.page).or_default();
            }
            let message = rules::page_message(&numbers, &title, first, &pc);
            pg.echo(message.clone());
            let further = made.split_off(1);
            let number = made.pop().map(|m| m.number).unwrap_or_default();
            Ok(PlcpageReply {
                page: id,
                number,
                title,
                slot: pc.slot,
                channels: pc.missing.iter().map(|i| i + first).collect(),
                further,
                tag: pc.tag,
                body: pc.body,
                message,
            })
        })
    }
}
