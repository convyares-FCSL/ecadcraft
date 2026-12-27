//! `wirelabelform`: a wire's number above its line or inline, for the wires named, whatever their type and the project say.

use std::collections::{BTreeMap, BTreeSet};

use ecad_model::connectivity::wiring::LabelForm;
use ecad_model::look::Look;
use ecad_model::{Document, Op, PageId, Route, RouteId, WireId};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::commands::run::{Cx, Generic, Outcome, Reply, Request};
use crate::error::CmdError;

ecad_model::word_enum! {
    /// How a wire's number is to be drawn.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum FormWord {
        /// Above the wire.
        Above,
        /// In a box in the wire's line.
        Inline,
        /// As its wire type and the project say.
        Setting,
    }
}

/// Draws the numbers of these wires above their lines or inline, on one page or on every one, whatever their wire type and
/// the project say; `setting` lets them follow those again. Where a wire's number is shown on another line of its net, that
/// one changes.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct WirelabelformParams {
    /// The wires.
    pub wires: Vec<WireId>,
    /// `above`, `inline` or `setting`.
    pub form: FormWord,
    /// Only on this page.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page: Option<PageId>,
}

/// What `wirelabelform` did.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct WirelabelformReply {
    /// How many numbers there are on the lines asked for.
    pub numbers: usize,
    /// How many of them changed.
    pub changed: usize,
}
impl Reply for WirelabelformReply {}

/// `wirelabelform`: a wire's number above its line, or inline.
pub enum Wirelabelform {}
impl Request for Wirelabelform {
    const ID: &'static str = "wirelabelform";
    type Params = WirelabelformParams;
    type Reply = WirelabelformReply;
}

/// The lines of `page` that show the numbers of `wires`, with how each is drawn now: a wire's own lines, else the line of
/// its net that shows the number for it.
pub fn lines_showing(doc: &Document, page: PageId, wires: &BTreeSet<WireId>, look: &dyn Look) -> BTreeMap<RouteId, LabelForm> {
    let shown = crate::wires::labels::numbers_shown(doc, page, look);
    let own: BTreeSet<WireId> = shown.iter().map(|(_, w, _)| *w).filter(|w| wires.contains(w)).collect();
    let conn = doc.connectivity();
    let nets: BTreeSet<_> = wires.difference(&own).filter_map(|w| conn.net_of_conductor(*w)).collect();
    let named = |w: &WireId| own.contains(w) || conn.net_of_conductor(*w).is_some_and(|n| nets.contains(&n));
    shown.into_iter().filter(|(_, w, _)| named(w)).map(|(r, _, form)| (r, form)).collect()
}

/// Line `r` with its number drawn as `form`; a form its wire's type and the project give anyway is not stored.
fn with_form(doc: &Document, route: &Route, r: RouteId, form: FormWord, draws: &crate::styles::wire::WireDraws) -> Route {
    let set = match form {
        FormWord::Above => Some(LabelForm::Above),
        FormWord::Inline => Some(LabelForm::Inline),
        FormWord::Setting => None,
    };
    let given = || crate::wires::routes::wire_of_route(doc, r).map(|w| draws.draw(doc, w).label_form);
    Route { label_form: set.filter(|f| given() != Some(*f)), ..route.clone() }
}

impl Generic for Wirelabelform {
    const TITLE: &'static str = "Wire Number Above or Inline";

    fn run(p: WirelabelformParams, cx: &mut Cx<'_>) -> Result<Outcome<WirelabelformReply>, CmdError> {
        let doc = cx.doc;
        if let Some(w) = p.wires.iter().find(|w| !doc.wires().contains_key(w)) {
            return Err(CmdError::not_found("wire", format!("No wire {}.", w.hex())));
        }
        if p.page.is_some_and(|x| !doc.pages().contains_key(&x)) {
            return Err(CmdError::NotFound(ecad_model::Noun::Page));
        }
        let wires: BTreeSet<WireId> = p.wires.into_iter().collect();
        let pages = p.page.map_or_else(|| doc.page_order().to_vec(), |x| vec![x]);
        let draws = crate::styles::wire::WireDraws::new(doc);
        let lines: BTreeSet<RouteId> = pages.into_iter().flat_map(|x| lines_showing(doc, x, &wires, cx.look).into_keys()).collect();
        let ops: Vec<Op> = lines
            .iter()
            .filter_map(|r| {
                let before = doc.routes().get(r)?;
                let after = with_form(doc, before, *r, p.form, &draws);
                (after != *before).then(|| Op::ModifyRoute { id: *r, before: before.clone(), after })
            })
            .collect();
        let label = match p.form {
            FormWord::Above => "Wire number above",
            FormWord::Inline => "Wire number inline",
            FormWord::Setting => "Wire number as the setting",
        };
        let reply = WirelabelformReply { numbers: lines.len(), changed: ops.len() };
        Ok(Outcome::edit_if_any(label, ops, reply))
    }
}
