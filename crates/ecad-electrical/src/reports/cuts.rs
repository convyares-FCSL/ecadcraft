//! How many pieces of one stock length a list of cuts takes.
//!
//! # The rule
//! The cuts are taken longest first, each from the first piece that still has room for it, else from a new piece. The
//! number of pieces is the number this cutting plan uses, so it is always enough; it can be one or two more than the
//! best plan there is, and is never less. A saw cut's loss counts between two cuts from one piece, when one was typed
//! (`bom.saw_cut`).
//!
//! A cut longer than the stock length cannot be made in one piece. It is never shared with other cuts: it takes as many
//! whole pieces of its own as cover it, and Checks says it ([`too_long`]).

use super::bom::Qty;

/// A part bought in pieces of one length and cut: what its BOM row says beside the number of pieces.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stock {
    /// The length of one piece, in metres.
    pub length: Qty,
    /// What one saw cut takes, in thousandths of a millimetre.
    pub saw: u32,
    /// The cut lengths, in metres, longest first.
    pub cuts: Vec<Qty>,
}

impl Stock {
    pub fn new(length: Qty, saw: u32, mut cuts: Vec<Qty>) -> Stock {
        // A length not known yet (a busbar that lies on no panel) is no cut to make.
        cuts.retain(|c| c.0 > 0);
        cuts.sort_by(|a, b| b.cmp(a));
        Stock { length, saw, cuts }
    }

    /// The pieces to buy.
    pub fn pieces(&self) -> usize {
        self.plan().len()
    }

    /// Which cuts each piece bought gives; a cut too long for a piece stands alone, followed by an empty entry for each
    /// further piece it takes.
    pub fn plan(&self) -> Vec<Vec<Qty>> {
        let (stock, saw) = (self.length.0.max(1).saturating_mul(1000), u64::from(self.saw));
        let mut pieces: Vec<Vec<Qty>> = Vec::new();
        // The room left in each piece, in thousandths of a millimetre.
        let mut left: Vec<u64> = Vec::new();
        let mut before: Option<(Qty, usize)> = None;
        for c in &self.cuts {
            let need = c.0.saturating_mul(1000);
            if need > stock {
                pieces.push(vec![*c]);
                left.push(0);
                for _ in 1..need.div_ceil(stock) {
                    pieces.push(Vec::new());
                    left.push(0);
                }
                continue;
            }
            // A piece without room for a cut has none for the next one of that length.
            let from = before.filter(|(q, _)| q == c).map_or(0, |(_, i)| i);
            let at = left.iter().skip(from).position(|l| *l >= need.saturating_add(saw)).map(|i| i + from);
            match at {
                Some(i) => {
                    if let (Some(p), Some(l)) = (pieces.get_mut(i), left.get_mut(i)) {
                        p.push(*c);
                        *l -= need + saw;
                    }
                }
                None => {
                    pieces.push(vec![*c]);
                    left.push(stock - need);
                }
            }
            before = Some((*c, at.unwrap_or(pieces.len() - 1)));
        }
        pieces
    }

    /// The cuts in words: "cut" and [`Self::lengths_text`].
    pub fn cuts_text(&self) -> String {
        format!("cut {}", self.lengths_text())
    }

    /// `1.2 m, 0.45 m, 0.45 m`: every cut, longest first.
    pub fn lengths_text(&self) -> String {
        self.cuts.iter().map(|c| format!("{c} m")).collect::<Vec<_>>().join(", ")
    }
}

/// Whether a cut of `cut` cannot be made from one piece of `stock`.
pub(crate) fn too_long(cut: Qty, stock: Qty) -> bool {
    cut > stock
}

/// A drawn length in millimetres as a cut to make: up to the next whole millimetre, so it is never short (a length that
/// is whole but for rounding stays as it is).
pub(crate) fn drawn_cut(mm: f64) -> Qty {
    Qty((mm.max(0.0) - 0.01).ceil().max(0.0).min(super::bom::MAX_QTY_MILLI as f64) as u64)
}
