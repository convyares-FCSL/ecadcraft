//! `cablecores`: a cable's offered cores, used, spare and over.

use ecad_model::{CableId, WireId};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::cables::cores::OfferSource;
use crate::commands::run::{Access, Cx, Generic, Outcome, Pages, Reply, Request};
use crate::error::CmdError;

/// A cable's offered cores: used, spare and over. Read only.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CablecoresParams {
    /// The cable.
    pub cable: CableId,
}

/// `cablecores`: a cable's cores.
pub enum Cablecores {}
impl Request for Cablecores {
    const ID: &'static str = "cablecores";
    type Params = CablecoresParams;
    type Reply = CablecoresReply;
}

impl Generic for Cablecores {
    const TITLE: &'static str = "Cable Cores";
    const PAGES: Pages = Pages::Any;
    const ACCESS: Access = Access::Reads;

    fn run(p: CablecoresParams, cx: &mut Cx<'_>) -> Result<Outcome<CablecoresReply>, CmdError> {
        let k = p.cable;
        let doc = cx.doc;
        let o = cx.derived.reports(doc);
        let row = o.cable_row(k).cloned().ok_or(CmdError::NotFound(ecad_model::Noun::Cable))?;
        let style = doc.settings().reference_style();
        let count = &row.count;
        let member = |i: usize, label: Option<String>, state: CoreState| {
            let w: Option<WireId> = row.members.get(i).copied();
            let wire = w.and_then(|w| o.wire(w)).and_then(|r| r.wire_number.clone());
            // A core is a chain of members through continuations, From to To.
            let (from, to) = o.chain_ends(&row, i, style);
            CoreRow { label, state, wire: w, wire_number: wire, from, to }
        };
        // The rows are the cable's core chains, each with its stored label.
        let stored = |i: usize| row.member_cores.get(i).cloned().flatten();
        let cores = match &count.offer {
            Some(offer) => offer
                .iter()
                .map(|label| match count.matched.iter().position(|m| m.as_deref() == Some(label.as_str())) {
                    Some(i) => member(i, Some(label.clone()), CoreState::Used),
                    // A spare core has no ends.
                    None => CoreRow { label: Some(label.clone()), state: CoreState::Spare, wire: None, wire_number: None, from: None, to: None },
                })
                .collect(),
            None => (0..row.members.len()).map(|i| member(i, stored(i), CoreState::Used)).collect(),
        };
        let over = count.over.iter().map(|i| member(*i, stored(*i), CoreState::Over)).collect();
        Ok(Outcome::answer(CablecoresReply {
            cable: k,
            tag: row.tag.clone(),
            offer: count.offer_text.clone(),
            source: count.source,
            used: count.used(),
            spare: count.offer.as_ref().map(|_| count.spare.clone()),
            cores,
            over,
        }))
    }
}

/// `cablecores`' answer: a cable's offered cores, used, spare and over.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct CablecoresReply {
    /// The cable.
    pub cable: CableId,
    /// Its tag.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tag: Option<String>,
    /// The cores offered, as written (`4G`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offer: Option<String>,
    /// Where the offer comes from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<OfferSource>,
    /// How many cores are used.
    pub used: usize,
    /// The offered cores not used, when there is an offer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spare: Option<Vec<String>>,
    /// The cores: the offer's, in order, or every member's when there is no offer.
    pub cores: Vec<CoreRow>,
    /// Members beyond the offer.
    pub over: Vec<CoreRow>,
}
impl Reply for CablecoresReply {}

/// Whether a core is used.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum CoreState {
    /// A wire runs on it.
    Used,
    /// Offered, with no wire.
    Spare,
    /// A wire beyond the offer.
    Over,
}

/// One core of a cable: a chain of members through continuations, From to To.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct CoreRow {
    /// Its label.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// Used, spare or over.
    pub state: CoreState,
    /// The wire on it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wire: Option<WireId>,
    /// That wire's number.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wire_number: Option<String>,
    /// Where the chain starts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    /// Where it ends.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<String>,
}
