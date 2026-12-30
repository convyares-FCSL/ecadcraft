//! `showonpage`: pick out a whole potential, every open end or a device's symbols over the pages.
//!
//! # Semantics
//! - The question is kept, not its answer: what is picked out is worked out for the page shown, so it follows an edit and a
//!   change of page. It stays until it is turned off, is never in the file and never prints.
//! - An open end is what Checks calls one ([`ecad_electrical::checks::open_ends`]); an end that goes on in a cable reference is not.
//! - Read only: nothing is recorded.

use std::collections::BTreeMap;

use ecad_canvas::doc::Handle;
use ecad_canvas::{CommandSpec, Session};
use ecad_electrical::CmdError;
use ecad_electrical::commands::run::{Reply, Request};
use ecad_electrical::wires::joining::{line_potential, lines_of_potential};
use ecad_electrical::wires::routes::routes_of_wire;
use ecad_model::{DeviceId, Document, PageId, Pt, Subject};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::commands::in_any_page;
use crate::commands::input::{Command, Typed, typed};
use crate::project::{Mapped, Project};

/// The commands of this module with a typed input.
pub(crate) const TYPED: &[Typed] = &[Typed::of::<Showonpage>()];

pub(crate) fn specs() -> Vec<CommandSpec> {
    vec![CommandSpec::new("showonpage", "Show on the Page", typed::<Showonpage>).noundo()]
}

const NO_DEVICE: &str = "Select a symbol of the device first.";

/// What is picked out over the pages.
#[derive(Debug, Clone, PartialEq)]
pub enum Shown {
    Potential(String),
    OpenEnds,
    Symbols(DeviceId),
}

impl Shown {
    /// Which kind of thing it is.
    pub const fn what(&self) -> What {
        match self {
            Shown::Potential(_) => What::Potential,
            Shown::OpenEnds => What::OpenEnds,
            Shown::Symbols(_) => What::Symbols,
        }
    }
}

/// Why no potential is picked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum NoPotential {
    #[error("Select a wire of the potential first.")]
    NoWire,
    #[error("This wire carries no potential.")]
    NotSet,
}

/// The potential of the first line or wire of `selection` on `page`: what [`What::Potential`] picks out.
///
/// # Errors
/// No line or wire is selected, or it carries no potential.
pub fn potential_picked(p: &Project, page: Option<PageId>, selection: &[Handle]) -> Result<String, NoPotential> {
    let doc = p.ledger.document();
    let line = |h: &Handle| match subject_of(p, page?, *h)? {
        Subject::Route(r) => Some(r),
        Subject::Wire(w) => routes_of_wire(doc, w).first().copied(),
        _ => None,
    };
    let route = selection.iter().take(crate::commands::MAX_HANDLES).find_map(line).ok_or(NoPotential::NoWire)?;
    line_potential(doc, route).ok_or(NoPotential::NotSet)
}

/// Which kind of thing to pick out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum What {
    /// Every line of one potential.
    Potential,
    /// Every free line end and every connection point nothing is on.
    OpenEnds,
    /// Every symbol of one device.
    Symbols,
    /// Turn it off.
    Nothing,
}

/// Picks out a whole potential, every open end or a device's symbols, on the page shown and any page opened after it. Records
/// nothing.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ShowonpageParams {
    /// What to pick out, or `nothing` to turn it off.
    pub what: What,
    /// The potential's name (default: the selected wire's).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub potential: Option<String>,
    /// The device (default: the selected symbol's).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device: Option<DeviceId>,
}

/// A page with something picked out on it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ShownPage {
    pub page: PageId,
    /// Its number.
    pub number: String,
    /// How many lines, ends or symbols.
    pub count: usize,
}

/// What `showonpage` picked out, by page.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ShowonpageReply {
    /// The pages it is on, in book order.
    pub pages: Vec<ShownPage>,
    /// What to tell the person.
    pub message: String,
}
impl Reply for ShowonpageReply {}

/// `showonpage`: pick out a potential, the open ends or a device's symbols.
pub enum Showonpage {}
impl Request for Showonpage {
    const ID: &'static str = "showonpage";
    type Params = ShowonpageParams;
    type Reply = ShowonpageReply;
}

impl Command for Showonpage {
    fn run(params: ShowonpageParams, s: &mut Session) -> Result<ShowonpageReply, CmdError> {
        let uid = s.state().ok().map(|x| x.uid);
        let selection = s.selection();
        in_any_page(s, |p, _| {
            let doc = p.ledger.document();
            let here = uid.and_then(|u| p.page_of(u));
            let subject = || here.and_then(|page| selection.iter().take(crate::commands::MAX_HANDLES).find_map(|h| subject_of(p, page, *h)));
            let shown = match params.what {
                What::Nothing => None,
                What::OpenEnds => Some(Shown::OpenEnds),
                What::Potential => Some(Shown::Potential(match &params.potential {
                    Some(n) => n.trim().to_owned(),
                    None => potential_picked(p, here, &selection).map_err(|why| CmdError::refused(why.to_string()))?,
                })),
                What::Symbols => Some(Shown::Symbols(match (params.device, subject()) {
                    (Some(d), _) if doc.devices().contains_key(&d) => d,
                    (Some(_), _) => return Err(CmdError::not_found("device", "No such device.")),
                    (None, Some(Subject::Device(d))) => d,
                    _ => return Err(CmdError::refused(NO_DEVICE)),
                })),
            };
            let pages = shown.as_ref().map(|w| pages_of(p, w)).unwrap_or_default();
            let message = message(doc, shown.as_ref(), &pages);
            p.display.shown = shown;
            Ok(ShowonpageReply { pages, message })
        })
    }
}

/// The line, wire or device the drawing object `h` on `page` stands for.
fn subject_of(p: &Project, page: PageId, h: Handle) -> Option<Subject> {
    let doc = p.ledger.document();
    let of = |r| doc.representations().get(&r).map(|x: &ecad_model::Representation| x.subject);
    let subject = match p.pages.get(&page)?.map.get(h)? {
        Mapped::Item(i) => doc.representation_of_item(i).map(|(_, r)| r.subject),
        Mapped::Label(w) => Some(Subject::Wire(w)),
        Mapped::Tee(r) => Some(Subject::Route(r)),
        Mapped::Tag(r) | Mapped::Marker(r, _) | Mapped::DeviceReference(r) => of(r),
        _ => None,
    };
    subject.filter(|x| matches!(x, Subject::Route(_) | Subject::Wire(_) | Subject::Device(_)))
}

/// The open places of `page`, less the ends that go on in a cable reference.
fn open_ends(p: &Project, page: PageId) -> Vec<Pt> {
    let quiet = crate::wires::commands::quiet_ends(p, page);
    let mut out = ecad_electrical::checks::open_ends::on_page(p.ledger.document(), page);
    out.retain(|at| !quiet.iter().any(|q| q.near(*at, p.tolerance)));
    out
}

fn pages_of(p: &Project, shown: &Shown) -> Vec<ShownPage> {
    let doc = p.ledger.document();
    let mut count: BTreeMap<PageId, usize> = BTreeMap::new();
    match shown {
        Shown::Potential(name) => {
            for r in lines_of_potential(doc, name) {
                if let Some(route) = doc.routes().get(&r) {
                    *count.entry(route.page).or_default() += 1;
                }
            }
        }
        Shown::OpenEnds => count.extend(doc.pages().keys().map(|page| (*page, open_ends(p, *page).len()))),
        Shown::Symbols(d) => {
            for (_, r) in doc.representations_of(Subject::Device(*d)) {
                *count.entry(r.page).or_default() += 1;
            }
        }
    }
    doc.page_order()
        .iter()
        .copied()
        .filter_map(|page| {
            let count = count.get(&page).copied().filter(|n| *n > 0)?;
            Some(ShownPage { page, number: ecad_electrical::references::cables::page_number(doc, page), count })
        })
        .collect()
}

fn message(doc: &Document, shown: Option<&Shown>, pages: &[ShownPage]) -> String {
    let n: usize = pages.iter().map(|p| p.count).sum();
    let many = |one: &str| if n == 1 { format!("1 {one}") } else { format!("{n} {one}s") };
    let what = match shown {
        None => return "Nothing is shown.".into(),
        Some(Shown::Potential(name)) if n == 0 => return format!("No line carries {name}."),
        Some(Shown::OpenEnds) if n == 0 => return "No open ends.".into(),
        Some(Shown::Potential(name)) => format!("{name}: {}", many("line")),
        Some(Shown::OpenEnds) => many("open end"),
        Some(Shown::Symbols(d)) => format!("{}: {}", ecad_electrical::devices::tags::tag_words(doc, *d), many("symbol")),
    };
    let list: Vec<&str> = pages.iter().take(12).map(|p| p.number.as_str()).collect();
    let more = if pages.len() > list.len() { ", …" } else { "" };
    format!("{what} on page {}{more}.", list.join(", "))
}

/// What is picked out on one page.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct OnPage {
    /// The lines of the potential, corner by corner.
    pub lines: Vec<Vec<Pt>>,
    /// The open ends.
    pub ends: Vec<Pt>,
    /// The device's symbols, each as its drawn handles.
    pub symbols: Vec<Vec<Handle>>,
}

/// What is picked out on `page` now.
pub fn on_page(p: &Project, page: PageId) -> OnPage {
    let doc = p.ledger.document();
    let mut out = OnPage::default();
    match &p.display.shown {
        None => {}
        Some(Shown::Potential(name)) => {
            out.lines = lines_of_potential(doc, name)
                .into_iter()
                .filter_map(|r| doc.routes().get(&r).filter(|x| x.page == page).map(|x| x.points.clone()))
                .collect();
        }
        Some(Shown::OpenEnds) => out.ends = open_ends(p, page),
        Some(Shown::Symbols(d)) => {
            out.symbols = doc
                .representations_of(Subject::Device(*d))
                .filter(|(_, r)| r.page == page)
                .filter_map(|(id, _)| crate::reports::device_list::symbol_target(p, id).map(|t| t.2))
                .filter(|h| !h.is_empty())
                .collect();
        }
    }
    out
}
