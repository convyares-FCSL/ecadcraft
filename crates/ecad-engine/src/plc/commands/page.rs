//! `plcpage`: a new drawn page with every channel
//! of a slot not drawn yet, its supplies and commons and, when it is drawn nowhere, its body; a CPU or bus coupler as any
//! other. What one sheet does not take goes on further pages after it. Several slots each have pages of their own, one slot
//! after another. One transaction.
//!
//! # Semantics
//! - The page goes last in `folder`, or after `after` (a page number as shown), else after the last page on which a slot
//!   of the first slot's node is drawn, else after the last drawn page, else at the end.
//! - A slot that is drawn whole is refused, so nothing is drawn twice.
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
use ecad_electrical::pages::commands::sheets as pages;
use ecad_electrical::plc::commands::page as rules;
use ecad_model::document::book::{self, Book};
use ecad_model::{DeviceId, FolderId, Op, Page, PageId};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::commands::input::{Command, typed};
use crate::commands::{in_any_page, plain_style};
use ecad_electrical::commands::input::{TextOrNumber, nullable};
use ecad_electrical::plc::channels::first_number;

/// The command `plcpage`.
pub(crate) fn specs() -> Vec<CommandSpec> {
    vec![CommandSpec::new("plcpage", "Add Slot to Project", typed::<Plcpage>).noundo()]
}

/// Adds a PLC slot to the project: a new page with every channel of it not drawn yet and its body; further pages take what one
/// sheet does not. A CPU or a bus coupler is a slot as any other. `with` adds more slots, each on pages of its own. One
/// transaction.
#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PlcpageParams {
    /// The slot: an ID or a tag.
    pub slot: String,
    /// More slots, by ID or tag, each on a page of its own after the ones before it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub with: Vec<String>,
    /// The page number the new page goes after (absent: after the node's last slot page).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<TextOrNumber>,
    /// The folder the pages go last in, instead of `after`; null for no folder.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub folder: Option<Option<FolderId>>,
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
    /// The slot.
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
    /// The slots of `with` and their pages, in order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub with: Vec<SlotPages>,
    /// What to tell the person.
    pub message: String,
}
impl Reply for PlcpageReply {}

/// A slot added with the first one, and its pages.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct SlotPages {
    /// The slot.
    pub slot: DeviceId,
    /// Its tag.
    pub tag: String,
    /// Its first page's title.
    pub title: String,
    /// Whether its body is drawn on them.
    pub body: bool,
    /// Its pages, in order.
    pub pages: Vec<FurtherPage>,
}

/// A page of a slot, or a further one.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct FurtherPage {
    /// The page.
    pub page: PageId,
    /// Its number.
    pub number: String,
    /// The channels drawn on it, by number as shown.
    pub channels: Vec<u32>,
}

/// `plcpage`: new pages for one slot or for several.
pub enum Plcpage {}
impl Request for Plcpage {
    const ID: &'static str = "plcpage";
    type Params = PlcpageParams;
    type Reply = PlcpageReply;
}

impl Command for Plcpage {
    fn run(params: PlcpageParams, s: &mut Session) -> Result<PlcpageReply, CmdError> {
        let after = params.after.map(|t| t.text());
        if after.is_some() && params.folder.is_some() {
            return Err(CmdError::input("give `after` or `folder`, not both"));
        }
        in_any_page(s, |p, pg| {
            let doc = p.ledger.document();
            let first = rules::page_slot(doc, &params.slot)?;
            let mut slots = vec![first];
            for with in &params.with {
                let pc = rules::page_slot(doc, with)?;
                if !slots.iter().any(|x| x.slot == pc.slot) {
                    slots.push(pc);
                }
            }
            let book = Book::of(doc);
            // Sheets are of the size of a new page.
            let of_a_page = p.ids.fresh();
            let outputs = p.derived().page_reports(doc);
            let sheets = slots.iter().map(|pc| rules::sheets(doc, of_a_page, pc)).collect::<Result<Vec<_>, _>>()?;
            let count = sheets.iter().map(Vec::len).sum();
            let (folder, index, numbers) = if let Some(folder) = params.folder {
                pages::check_folder(doc, folder)?;
                let (folder, index, place) = pages::new_page_at(doc, book, folder, None)?;
                (folder, index, pages::next_numbers(doc, book, folder, place, outputs, count))
            } else {
                let before = slots.first().map(|pc| rules::after_page(doc, book, pc.slot, after.as_deref())).transpose()?.flatten();
                let position = before.and_then(|b| book.position(b)).map_or(book.order.len() + 1, |x| x + 1);
                let folder = before.and_then(|b| book::folder_of(doc, b)).filter(|f| doc.folders().contains_key(f));
                let index = before.and_then(|b| doc.page_order().iter().position(|x| *x == b)).map_or(doc.page_order().len(), |i| i + 1);
                (folder, index, pages::default_numbers(doc, book, before, position, outputs, count))
            };
            let style = plain_style(p);
            let mut numbers = numbers.into_iter();
            let (mut ops, mut made) = (Vec::new(), Vec::new());
            for (pc, sheets) in slots.iter().zip(&sheets) {
                let title = rules::title(doc, pc.slot, pc.ty);
                let first = first_number(doc, pc.slot);
                let mut used = ecad_electrical::devices::placing::labels_of(doc, pc.slot);
                let mut of_slot = Vec::new();
                for (k, (sheet, number)) in sheets.iter().zip(numbers.by_ref()).enumerate() {
                    let page: PageId = p.ids.fresh();
                    let mut new_page = Page::new(pages::page_title(&rules::sheet_title(&title, k))?);
                    new_page.number = ecad_model::PageNo::parse(&number);
                    new_page.folder = folder;
                    let before = made.iter().map(|x: &SlotPages| x.pages.len()).sum::<usize>();
                    ops.push(Op::AddPage { id: page, page: new_page, index: index + before + k });
                    rules::plan_sheet(&p.ledger, &mut p.ids, &mut p.indexes.tag_high, page, &style, pc, sheet, &mut used, &mut ops)?;
                    of_slot.push(FurtherPage { page, number, channels: sheet.channels.iter().map(|i| i + first).collect() });
                }
                made.push(SlotPages { slot: pc.slot, tag: pc.tag.clone(), title, body: pc.body, pages: of_slot });
            }
            let label = if made.len() == 1 { "Add slot to project" } else { "Add slots to project" };
            p.apply_edit(pg, "plcpage", label, ops)?;
            for m in made.iter().flat_map(|x| &x.pages) {
                p.pages.entry(m.page).or_default();
            }
            let all: Vec<String> = made.iter().flat_map(|x| &x.pages).map(|m| m.number.clone()).collect();
            let with = made.split_off(1);
            let nothing = || CmdError::refused("No page was made.");
            let (pc, mut one) = slots.first().zip(made.pop()).ok_or_else(nothing)?;
            let further = one.pages.split_off(1);
            let page = one.pages.pop().ok_or_else(nothing)?;
            let shown = first_number(p.ledger.document(), pc.slot);
            let message = if with.is_empty() {
                rules::page_message(&all, &one.title, shown, pc)
            } else {
                let tags: Vec<&str> = std::iter::once(&one).chain(&with).map(|x| x.tag.as_str()).collect();
                rules::pages_message(&all, &tags)
            };
            pg.echo(message.clone());
            Ok(PlcpageReply {
                page: page.page,
                number: page.number,
                title: one.title,
                slot: one.slot,
                channels: pc.missing.iter().map(|i| i + shown).collect(),
                further,
                tag: one.tag,
                body: one.body,
                with,
                message,
            })
        })
    }
}
