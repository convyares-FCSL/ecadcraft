//! The type, colour and size given by hand to the wires as they are drawn.
//!
//! Each counts on its own over what the wire's potential brings ([`crate::styles::wire`]); one left out stays the
//! potential's. They are kept on a wire, which a line is once it joins two connection points: a line with an open end has
//! none to keep them on.

use std::collections::BTreeSet;

use ecad_model::objects::wire::{Colours, Wire, WireSize};
use ecad_model::{Document, Ledger, Op, RouteId, StyleRef};

use super::routes::wires_of_route;
use crate::CmdError;
use crate::styles::wire::CATALOGUE;

/// What is given by hand.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ByHand {
    pub wire_type: Option<StyleRef>,
    pub colours: Option<Colours>,
    pub size: Option<WireSize>,
}

/// The colour a person typed.
///
/// # Errors
/// It is no wire colour, in words.
pub fn colours(text: &str) -> Result<Colours, CmdError> {
    Colours::parse(text).ok_or_else(|| {
        let text = crate::cables::clip(text);
        CmdError::refused(format!("{text:?} is not a colour list: give 1 to 3 IEC 60757 colours (BU, GN/YE, BLK, Brown)."))
    })
}

/// The size a person typed.
///
/// # Errors
/// It is no wire size, in words.
pub fn size(text: &str) -> Result<WireSize, CmdError> {
    WireSize::parse(text).ok_or_else(|| {
        CmdError::refused(format!("{:?} is not a wire size: give mm\u{b2} (2.5) or a US size (18 AWG, 250 kcmil).", crate::cables::clip(text)))
    })
}

impl ByHand {
    /// What the texts of a command say: a type by its name or ID, a colour and a size.
    ///
    /// # Errors
    /// No such type; no colour; no size.
    pub fn read(doc: &Document, wire_type: Option<&str>, colour: Option<&str>, wire_size: Option<&str>) -> Result<ByHand, CmdError> {
        Ok(ByHand {
            wire_type: wire_type.map(|t| crate::styles::find(doc, &CATALOGUE, t)).transpose()?,
            colours: colour.map(colours).transpose()?,
            size: wire_size.map(size).transpose()?,
        })
    }

    /// The colours a wire given potential `potential` is seen in: these by hand, else the potential's.
    pub fn colours_on(&self, doc: &Document, potential: Option<&str>) -> Option<Colours> {
        self.colours.clone().or_else(|| doc.settings().wiring.potential(potential?)?.colours.clone())
    }

    pub fn is_empty(&self) -> bool {
        *self == ByHand::default()
    }

    /// The ops that follow `ops` to give it to the wires of the lines `drawn` there; a line that carries none has nothing to
    /// give it to.
    ///
    /// # Semantics
    /// The wires a line carries are made by the commit's rewrite, so that rewrite is run here on the document as `ops` leave
    /// it and its ops go along: the commit's own then finds nothing left to do. Nothing is copied.
    ///
    /// # Errors
    /// As a commit of `ops`.
    pub fn given(&self, ledger: &mut Ledger, ops: &[Op], drawn: &[RouteId]) -> Result<Vec<Op>, CmdError> {
        if self.is_empty() {
            return Ok(Vec::new());
        }
        Ok(ledger.with_applied_and_rewrite(ops, |doc, rewritten| {
            let (mut out, mut seen) = (rewritten.to_vec(), BTreeSet::new());
            for route in drawn {
                for id in wires_of_route(doc, *route).into_iter().filter(|w| seen.insert(*w)) {
                    let Some(before) = doc.wires().get(&id) else { continue };
                    let after = Wire {
                        wire_type: self.wire_type.clone().or_else(|| before.wire_type.clone()),
                        colours: self.colours.clone().or_else(|| before.colours.clone()),
                        size: self.size.or(before.size),
                        ..before.clone()
                    };
                    if after != *before {
                        out.push(Op::ModifyWire { id, before: before.clone(), after });
                    }
                }
            }
            out
        })?)
    }
}
