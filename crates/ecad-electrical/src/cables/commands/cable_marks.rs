//! `cablemark`: a twist or a screen drawn on a cable's cores. The rules are [`crate::cables::cable_marks`].

use std::collections::BTreeMap;

use ecad_model::{Form, Item, ItemId, ItemKind, Op, Representation, RepresentationId, Role, Subject, SymbolInstance};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::cables::cable_marks::{MarkSymbol, Takes, cable_near, fit, wide_screen_for};
use crate::cables::layout::key;
use crate::commands::input::Point;
use crate::commands::run::{Access, Cx, Generic, Outcome, Reply, Request};
use crate::error::CmdError;
use crate::symbols::Starter;

/// Draws a cable mark on a cable's cores: a twist on two of them, or a screen round a pair, a group or all of them. The cores, their nets and the wire list stay as
/// they are.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CablemarkParams {
    /// The cable: an ID or a tag (`-W70`); default: the cable whose core is drawn nearest `at`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cable: Option<String>,
    /// `twist` (the cores cross), `screen` (a ring round them), or a piece of a long screen round two cores:
    /// `screenstart`, `screenmiddle`, `screenend`, `screenearth` (its end, earthed).
    pub symbol: MarkSymbol,
    /// Where on the cores: between the two it sits on.
    #[schemars(with = "[f64; 2]")]
    pub at: Point,
    /// The cores' direction there: 0 runs up the page, 90 across; default: the nearest core line's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub degrees: Option<f64>,
    /// A screen round every core of the cable there, not only the pair or group of the nearest.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub all: bool,
}

/// The mark drawn and the cores it sits on.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq)]
pub struct CablemarkReply {
    /// The mark (its representation).
    pub representation: String,
    /// The labels of the cores it sits on, as the cable lists them (`1`, `BK`); empty for a core with none.
    pub cores: Vec<String>,
}
impl Reply for CablemarkReply {}

/// `cablemark`: a twist or a screen on a cable's cores.
pub enum Cablemark {}
impl Request for Cablemark {
    const ID: &'static str = "cablemark";
    type Params = CablemarkParams;
    type Reply = CablemarkReply;
}

impl Generic for Cablemark {
    const TITLE: &'static str = "Cable Mark";
    const ACCESS: Access = Access::Edits;

    fn run(p: CablemarkParams, cx: &mut Cx<'_>) -> Result<Outcome<CablemarkReply>, CmdError> {
        let page = cx.page.ok_or(CmdError::refused("Open a page first."))?;
        if p.degrees.is_some_and(|d| !d.is_finite()) {
            return Err(CmdError::input("`degrees` must be a number"));
        }
        let k = match p.cable.as_deref() {
            Some(t) => crate::cables::commands::cables::cable_named(cx.doc, t)?,
            None => cable_near(cx.doc, page, p.at.0)
                .ok_or(CmdError::not_found("cable core", "No cable core is drawn there. Click between two cores of a cable."))?,
        };
        let takes = match (p.symbol, p.all) {
            (MarkSymbol::Screen, true) => Takes::All,
            (MarkSymbol::Screen, false) => Takes::Group,
            (MarkSymbol::Twist, false) => Takes::Two,
            (MarkSymbol::Twist, true) => return Err(CmdError::refused("A twist crosses two cores; `all` is for a screen.")),
            (MarkSymbol::ScreenStart | MarkSymbol::ScreenMiddle | MarkSymbol::ScreenEnd | MarkSymbol::ScreenEarth, false) => Takes::Two,
            (MarkSymbol::ScreenStart | MarkSymbol::ScreenMiddle | MarkSymbol::ScreenEnd | MarkSymbol::ScreenEarth, true) => {
                return Err(CmdError::refused("A piece of a screen goes round two cores; `all` is for the screen's ring."));
            }
        };
        let mut f = fit(cx.doc, page, k, p.at.0, p.degrees, takes, cx.tolerance)?;
        let starter: &Starter = crate::symbols::catalogue::starter(p.symbol.key());
        let mut ops = Vec::new();
        let def = if f.cores.len() > 2 {
            f.placement.scale = crate::cables::marks::scale(cx.doc);
            wide_screen_for(cx.doc, cx.ids, f.span / f.placement.scale, &mut ops)?
        } else {
            crate::symbols::catalogue::definition_for(cx.doc, cx.ids, starter, &mut ops)?
        };
        let (item, rep): (ItemId, RepresentationId) = (cx.ids.fresh(), cx.ids.fresh());
        ops.push(Op::AddItem {
            id: item,
            item: Item::new(page, cx.plain.clone(), ItemKind::Symbol(SymbolInstance { definition: def, placement: f.placement })),
        });
        ops.push(Op::LinkRepresentation {
            id: rep,
            rep: Representation {
                texts: Default::default(),
                description: None,
                subject: Subject::Cable(k),
                page,
                form: Form::Symbol,
                role: Role::CableMark,
                items: vec![item],
                connection_points: BTreeMap::new(),
                locked: false,
                draws: Default::default(),
            },
        });
        let c = cx.doc.cables().get(&k);
        let cores = f
            .cores
            .iter()
            .map(|w| {
                c.and_then(|c| c.cores.iter().find(|m| key(m.position) == key(*w)))
                    .and_then(|m| m.label.as_ref())
                    .map(ToString::to_string)
                    .unwrap_or_default()
            })
            .collect();
        let label = match p.symbol {
            MarkSymbol::Twist => "Twisted pair mark",
            MarkSymbol::Screen => "Screen mark",
            MarkSymbol::ScreenStart | MarkSymbol::ScreenMiddle | MarkSymbol::ScreenEnd | MarkSymbol::ScreenEarth => "Piece of a screen",
        };
        Ok(Outcome::edit(label, ops, CablemarkReply { representation: rep.hex(), cores }))
    }
}
