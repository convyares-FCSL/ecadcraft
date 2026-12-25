//! `cabletakeoff`: wires come off the cable they are a core of. The wire, its number and its lines stay; the core is
//! spare again, on its label, and leaves every slash that showed it (the passes after the command do that).

use std::collections::BTreeSet;

use ecad_model::{CableId, CoreLabel, CorePosition, Document, Op, WireId};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::cables::cable_title;
use crate::cables::slash::{MAX_CABLE_MEMBERS, name_list, position_name};
use crate::commands::input::Bounded;
use crate::commands::run::{Cx, Generic, Outcome, Reply, Request};
use crate::error::CmdError;

/// Takes wires off the cable they are in: each wire stays as drawn, and its core is spare again.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CabletakeoffParams {
    /// The wires.
    pub wires: Bounded<WireId, 1, MAX_CABLE_MEMBERS>,
}

/// `cabletakeoff`'s answer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct CabletakeoffReply {
    /// The cables the wires were in.
    pub cables: Vec<CableId>,
    /// What to tell the person.
    pub message: String,
}
impl Reply for CabletakeoffReply {}

/// `cabletakeoff`: wires come off their cable.
pub enum Cabletakeoff {}
impl Request for Cabletakeoff {
    const ID: &'static str = "cabletakeoff";
    type Params = CabletakeoffParams;
    type Reply = CabletakeoffReply;
}

impl Generic for Cabletakeoff {
    const TITLE: &'static str = "Take off cable";

    fn run(p: CabletakeoffParams, cx: &mut Cx<'_>) -> Result<Outcome<CabletakeoffReply>, CmdError> {
        let doc = cx.doc;
        let wires: BTreeSet<WireId> = p.wires.0.iter().copied().collect();
        let name = |w: WireId| position_name(doc, CorePosition::Wire(w));
        let mut cables: BTreeSet<CableId> = BTreeSet::new();
        for w in &wires {
            if !doc.wires().contains_key(w) {
                return Err(CmdError::NotFound(ecad_model::Noun::Wire));
            }
            let of = doc.cables_of(*w);
            if of.is_empty() {
                return Err(CmdError::refused(format!("{} is in no cable. Nothing was changed.", capital(&name(*w)))));
            }
            cables.extend(of);
        }
        let mut ops = Vec::new();
        for k in &cables {
            let Some(cable) = doc.cables().get(k) else { continue };
            let mut after = cable.clone();
            // The labels already spare: a second core of one label goes rather than being listed twice.
            let mut spare: BTreeSet<CoreLabel> =
                cable.cores.iter().filter(|c| c.position == CorePosition::Unplaced).filter_map(|c| c.label.clone()).collect();
            after.cores.clear();
            for core in &cable.cores {
                let Some(w) = core.wire().filter(|w| wires.contains(w)) else {
                    after.cores.push(core.clone());
                    continue;
                };
                if !core.through.is_empty() {
                    return Err(CmdError::refused(format!("{} Nothing was changed.", goes_on(doc, *k, w))));
                }
                after.cores.extend(core.off_line(&[]).filter(|c| c.label.as_ref().is_none_or(|l| spare.insert(l.clone()))));
            }
            ops.extend(Op::modify_cable(*k, cable, after));
        }
        let names: Vec<String> = wires.iter().map(|w| name(*w)).collect();
        let tags: Vec<String> = cables.iter().map(|k| cable_title(doc, *k)).collect();
        let message = format!("Taken off {}: {}. Undo with Ctrl Z.", name_list(&tags), name_list(&names));
        let answer = CabletakeoffReply { cables: cables.into_iter().collect(), message };
        Ok(Outcome::edit("Take off cable", ops, answer).echo_message())
    }
}

/// Why wire `w` can't come off its cable, if it can't.
pub fn kept_by(doc: &Document, w: WireId) -> Option<String> {
    let goes = |k: &CableId| doc.cables().get(k).is_some_and(|c| c.cores.iter().any(|c| c.wire() == Some(w) && !c.through.is_empty()));
    let k = doc.cables_of(w).iter().copied().find(goes)?;
    Some(goes_on(doc, k, w))
}

/// Wire `w` goes on to another page as a core of cable `k`.
fn goes_on(doc: &Document, k: CableId, w: WireId) -> String {
    let name = capital(&position_name(doc, CorePosition::Wire(w)));
    format!("{name} goes on to another page with {}: delete the cable's reference there first.", cable_title(doc, k))
}

/// `text` with a capital first letter.
fn capital(text: &str) -> String {
    let mut c = text.chars();
    c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
}
